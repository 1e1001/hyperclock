//! there's seemingly no way to get the type of literal so we just guess
//! code vaguely copied from syn, hence the name
use proc_macro::Literal;

pub fn lit_to_lua(v: Literal) -> Vec<u8> {
	let string = v.to_string();
	let v = string.as_bytes();
	match v.first().copied().unwrap_or_default() {
		b'"' => {
			assert_eq!(v.last(), Some(&b'"'));
			assert!(v.len() >= 2);
			parse_escapes(&v[1..v.len() - 1], b'"')
		}
		b'r' => strip_raw(&v[1..]),
		b'\'' => {
			assert_eq!(v.last(), Some(&b'\''));
			assert!(v.len() >= 2);
			parse_escapes(&v[1..v.len() - 1], b'\'')
		}
		b'b' => match v.get(1).copied().unwrap_or_default() {
			b'"' => {
				assert_eq!(v.last(), Some(&b'"'));
				assert!(v.len() >= 3);
				parse_escapes(&v[2..v.len() - 1], b'"')
			}
			b'r' => strip_raw(&v[2..]),
			b'\'' => {
				assert_eq!(v.last(), Some(&b'\''));
				assert!(v.len() >= 3);
				parse_escapes(&v[2..v.len() - 1], b'\'')
			}
			_ => panic!("invalid literal: {string}"),
		},
		b'0'..=b'9' | b'-' => parse_lit_int(&string)
			.or_else(|| parse_lit_float(&string))
			.map(|v| v.0.into_string())
			.unwrap_or(string)
			.into_bytes(),
		// syn checks for true / false, what the fuck?
		_ => panic!("Invalid literal: {string}"),
	}
}

fn strip_raw(mut text: &[u8]) -> Vec<u8> {
	while text[0] == b'#' {
		text = &text[1..];
	}
	while text[text.len() - 1] == b'#' {
		text = &text[..text.len() - 1];
	}
	assert!(text.len() >= 2);
	assert_eq!(text[0], b'"');
	assert_eq!(text[text.len() - 1], b'"');
	let mut out = vec![b'"'];
	for ch in &text[1..text.len() - 1] {
		match ch {
			b'"' => out.extend_from_slice(b"\\\""),
			b'\n' => out.extend_from_slice(b"\\n"),
			b'\r' => out.extend_from_slice(b"\\r"),
			b'\\' => out.extend_from_slice(b"\\\\"),
			_ => out.push(*ch),
		}
	}
	out.push(b'"');
	out
}

fn parse_escapes(mut text: &[u8], quote: u8) -> Vec<u8> {
	let mut out = vec![quote];
	while !text.is_empty() {
		match text[0] {
			// lua actually supports all of the rust escapes!
			b'\\' if text.len() >= 2 => {
				out.push(b'\\');
				out.push(text[1]);
				text = &text[2..];
			}
			ch => {
				if ch == quote {
					out.push(b'\\');
				}
				out.push(ch);
				text = &text[1..];
			}
		}
	}
	out.push(quote);
	out
}

// now *this* is just copied straight from syn

fn byte<S: AsRef<[u8]> + ?Sized>(s: &S, idx: usize) -> u8 {
	let s = s.as_ref();
	if idx < s.len() {
		s[idx]
	} else {
		0
	}
}

fn xid_ok(symbol: &str) -> bool {
	let mut chars = symbol.chars();
	let first = chars.next().unwrap();
	if !(first == '_' || unicode_ident::is_xid_start(first)) {
		return false;
	}
	for ch in chars {
		if !unicode_ident::is_xid_continue(ch) {
			return false;
		}
	}
	true
}

// modified to return base 16
fn parse_lit_int(mut s: &str) -> Option<(Box<str>, Box<str>)> {
	let negative = byte(s, 0) == b'-';
	if negative {
		s = &s[1..];
	}

	let base = match (byte(s, 0), byte(s, 1)) {
		(b'0', b'x') => {
			s = &s[2..];
			16
		}
		(b'0', b'o') => {
			s = &s[2..];
			8
		}
		(b'0', b'b') => {
			s = &s[2..];
			2
		}
		(b'0'..=b'9', _) => 10,
		_ => return None,
	};
	// but base-16 lmao
	let mut digits = Vec::new();
	let mut has_digit = false;
	'outer: loop {
		let b = byte(s, 0);
		let digit = match b {
			b'0'..=b'9' => b - b'0',
			b'a'..=b'f' if base > 10 => b - b'a' + 10,
			b'A'..=b'F' if base > 10 => b - b'A' + 10,
			b'_' => {
				s = &s[1..];
				continue;
			}
			// If looking at a floating point literal, we don't want to
			// consider it an integer.
			b'.' if base == 10 => return None,
			b'e' | b'E' if base == 10 => {
				let mut has_exp = false;
				for (i, b) in s[1..].bytes().enumerate() {
					match b {
						b'_' => {}
						b'-' | b'+' => return None,
						b'0'..=b'9' => has_exp = true,
						_ => {
							let suffix = &s[1 + i..];
							if has_exp && xid_ok(suffix) {
								return None;
							} else {
								break 'outer;
							}
						}
					}
				}
				if has_exp {
					return None;
				} else {
					break;
				}
			}
			_ => break,
		};

		if digit >= base {
			return None;
		}

		has_digit = true;
		// digits *= base;
		// digits += digit;
		let mut carry = digit;
		for digit in &mut digits {
			let prod = *digit * base + carry;
			*digit = prod & 15;
			carry = prod >> 4;
		}
		if carry != 0 {
			digits.push(carry);
		}
		s = &s[1..];
	}

	if !has_digit {
		return None;
	}

	let suffix = s;
	if suffix.is_empty() || xid_ok(suffix) {
		let mut repr = String::with_capacity(digits.len() + 2);
		repr.push_str("0x");
		let mut iter = digits.iter().rev().peekable();
		while let Some(0) = iter.peek() {
			iter.next();
		}
		repr.extend(iter.map(|v| match v {
			0..=9 => v + b'0',
			10.. => v - 10 + b'A',
		} as char));
		if repr.len() == 2 {
			repr.push('0');
		}
		if negative {
			repr.insert(0, '-');
		}
		Some((repr.into_boxed_str(), suffix.to_owned().into_boxed_str()))
	} else {
		None
	}
}

// Returns base 10 digits and suffix.
pub(crate) fn parse_lit_float(input: &str) -> Option<(Box<str>, Box<str>)> {
	// Rust's floating point literals are very similar to the ones parsed by
	// the standard library, except that rust's literals can contain
	// ignorable underscores. Let's remove those underscores.

	let mut bytes = input.to_owned().into_bytes();

	let start = (*bytes.first()? == b'-') as usize;
	match bytes.get(start)? {
		b'0'..=b'9' => {}
		_ => return None,
	}

	let mut read = start;
	let mut write = start;
	let mut has_dot = false;
	let mut has_e = false;
	let mut has_sign = false;
	let mut has_exponent = false;
	while read < bytes.len() {
		match bytes[read] {
			b'_' => {
				// Don't increase write
				read += 1;
				continue;
			}
			b'0'..=b'9' => {
				if has_e {
					has_exponent = true;
				}
				bytes[write] = bytes[read];
			}
			b'.' => {
				if has_e || has_dot {
					return None;
				}
				has_dot = true;
				bytes[write] = b'.';
			}
			b'e' | b'E' => {
				match bytes[read + 1..]
					.iter()
					.find(|b| **b != b'_')
					.unwrap_or(&b'\0')
				{
					b'-' | b'+' | b'0'..=b'9' => {}
					_ => break,
				}
				if has_e {
					if has_exponent {
						break;
					} else {
						return None;
					}
				}
				has_e = true;
				bytes[write] = b'e';
			}
			b'-' | b'+' => {
				if has_sign || has_exponent || !has_e {
					return None;
				}
				has_sign = true;
				if bytes[read] == b'-' {
					bytes[write] = bytes[read];
				} else {
					// Omit '+'
					read += 1;
					continue;
				}
			}
			_ => break,
		}
		read += 1;
		write += 1;
	}

	if has_e && !has_exponent {
		return None;
	}

	let mut digits = String::from_utf8(bytes).unwrap();
	let suffix = digits.split_off(read);
	digits.truncate(write);
	if suffix.is_empty() || xid_ok(&suffix) {
		Some((digits.into_boxed_str(), suffix.into_boxed_str()))
	} else {
		None
	}
}
