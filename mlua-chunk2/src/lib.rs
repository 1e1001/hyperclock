#![feature(proc_macro_quote, proc_macro_span)]
#![allow(unreachable_code)]

use hashbrown::HashMap;
use proc_macro::{
	Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree, quote,
};

mod mini_syn;

// mangling mode
// token tree → string -> encoded
// _RS<chunk*>
// chunk:
//  ([0-9A-Za-j_])[0-9A-Za-z_]{$1}([k-z][k-z])+
// enumeration mode
// counter -> encoded
// _RS_<b63>

#[derive(Debug)]
enum TokenFlat {
	Punct(char, Spacing, Span),
	Literal(Literal),
	Ident(Ident),
}

impl TokenFlat {
	fn span(&self) -> Span {
		match self {
			TokenFlat::Punct(_, _, v) => *v,
			TokenFlat::Literal(v) => v.span(),
			TokenFlat::Ident(v) => v.span(),
		}
	}
}

/// Create a chunk but better than the one `mlua` provides.
///
/// A number of differences exist between this, regular lua, and even
/// `mlua::chunk!`. Most tokens are copied directly into the source, but a
/// number of "escapes" exist:
/// - `$<ident>`: direct capture a variable
/// - `$(<expr>)`: direct capture an expression, deduplicates identical
///   expressions
/// - `${<block>}`: direct capture a block, does not deduplicate
/// - `r#x<x><x>` - output a literal byte in hex
/// - `r#s` - skip the next token (not token tree)
/// - `r#f<f>` - hexadecimal float, use m/M for negative exponent
/// - `r#d` - floor division token `//`
/// - `r#crate <path> ;` - set the name of the mlua crate to reference, defaults
///   to `::mlua`, should only be used once in a block
///
/// Additionally string parsing:
/// - all byte-string markers are ignored
/// - `"string"` maps to a regular string
/// - `r#…"byte raw string"#…` maps to a raw string (parsed without escapes)
/// - `'c'` maps to a single character string
///
/// ```
/// chunk! {
/// 	local hello = "from lua"
/// 	print("hello " .. hello)
/// }
/// ```
#[proc_macro]
pub fn chunk(input: TokenStream) -> TokenStream {
	let mut source = Vec::new();
	let mut captures_dedup = HashMap::new();
	let mut captures = Vec::new();
	let mut mlua = quote! { ::mlua };
	enum State {
		Regular,
		FirstCapture,
		Capture,
		SkipToken,
		CrateLabel,
	}
	#[derive(Clone, Copy, PartialEq, Eq)]
	enum PrevMode {
		Regular,
		Separate,
		Skip,
	}
	let mut state = State::Regular;
	// parsing here
	let mut prev_line = 1;
	// in FirstCapture, Capture, CrateLabel: paren depth
	let mut prev_column = 1;
	let mut prev_mode = PrevMode::Regular;
	let mut capture = Vec::new();
	fn push_capture<'a>(
		captures_dedup: &'a mut HashMap<String, String>,
		captures: &'a mut Vec<(String, TokenTree)>,
		token: TokenTree,
	) -> &'a str {
		let dedup = match &token {
			TokenTree::Group(v) => v.delimiter() != Delimiter::Brace,
			TokenTree::Ident(_) => true,
			TokenTree::Punct(v) => panic!("Just `{v}` not allowed in capture"),
			TokenTree::Literal(_) => true,
		};
		if dedup {
			let text = token.to_string();
			captures_dedup.entry(text.clone()).or_insert_with(|| {
				let id = mangle_id(text.as_bytes());
				captures.push((id.clone(), token.clone()));
				id
			})
		} else {
			let id = counter_id(captures.len());
			captures.push((id, token.clone()));
			&captures.last().unwrap().0
		}
	}
	fold_tree(input, &mut |token| match state {
		State::Regular => {
			let mut span = token.span();
			let line = span.line();
			let column = span.column();
			if line > prev_line {
				source.extend(std::iter::repeat_n(b'\n', line - prev_line));
			}
			if line > prev_line {
				prev_mode = PrevMode::Regular;
			} else if column > prev_column && prev_mode != PrevMode::Skip {
				source.push(b' ');
				prev_mode = PrevMode::Regular;
			}
			match token {
				TokenFlat::Ident(v) => {
					let v = v.to_string();
					if v.starts_with("r#") {
						match &v.as_bytes()[2..] {
							[b'x', a, b] => {
								fn parse_hex(v: u8) -> u8 {
									match v {
										b'0'..=b'9' => v - b'0',
										b'a'..=b'f' => v - b'a' + 10,
										b'A'..=b'F' => v - b'A' + 10,
										_ => panic!("invalid hex digit {:?}", v as char),
									}
								}
								source.push(parse_hex(*a) << 4 | parse_hex(*b));
								prev_mode = PrevMode::Skip;
							},
							[b's'] => {
								state = State::SkipToken;
							},
							[b'd'] => {
								source.extend_from_slice(b"//");
								prev_mode = PrevMode::Regular;
							},
							[b'f', c @ ..] => {
								source.extend(
									c.iter()
										.copied()
										.map(|v| if v == b'm' || v == b'M' { b'-' } else { v }),
								);
								prev_mode = PrevMode::Separate;
							},
							b"crate" => {
								mlua = TokenStream::new();
								state = State::CrateLabel;
							},
							_ => panic!("invalid r#value {v}"),
						}
					} else {
						if prev_mode == PrevMode::Separate {
							source.push(b' ');
						}
						source.extend_from_slice(v.as_bytes());
						prev_mode = PrevMode::Separate;
					}
					span = span.end();
				},
				TokenFlat::Punct('$', ..) => state = State::FirstCapture,
				TokenFlat::Punct(ch, spacing, _) => {
					// cursed char -> utf8 bytes conversion
					source.extend(ch.encode_utf8(&mut [0; 4]).as_bytes());
					match spacing {
						Spacing::Alone => prev_mode = PrevMode::Separate,
						Spacing::Joint => prev_mode = PrevMode::Regular,
					}
					span = span.end();
				},
				TokenFlat::Literal(v) => {
					let text = mini_syn::lit_to_lua(v);
					source.extend_from_slice(&text);
					span = span.end();
				},
			}
			prev_line = span.line();
			prev_column = span.column();
		},
		State::FirstCapture => match token {
			TokenFlat::Punct('(' | '{' | '[' | '\x00', ..) => {
				prev_column = 1;
				state = State::Capture;
				//capture.push(token);
			},
			TokenFlat::Punct(ch, ..) => panic!("Invalid capture {ch}"),
			TokenFlat::Literal(ref v) => {
				let id =
					push_capture(&mut captures_dedup, &mut captures, TokenTree::Literal(v.clone()));
				let span = token.span().end();
				source.extend_from_slice(id.as_bytes());
				prev_line = span.line();
				prev_column = span.column();
				prev_mode = PrevMode::Separate;
				state = State::Regular;
			},
			TokenFlat::Ident(ref v) => {
				let id =
					push_capture(&mut captures_dedup, &mut captures, TokenTree::Ident(v.clone()));
				let span = token.span().end();
				source.extend_from_slice(id.as_bytes());
				prev_line = span.line();
				prev_column = span.column();
				prev_mode = PrevMode::Separate;
				state = State::Regular;
			},
		},
		State::Capture => match token {
			TokenFlat::Punct('(' | '{' | '[' | '\x00', ..) => {
				prev_column += 1;
				capture.push(token);
			},
			TokenFlat::Punct(p @ (')' | '}' | ']' | '\x01'), ..) => match prev_column {
				0 => panic!("too many close parens in Capture"),
				1 => {
					let span = token.span().end();
					let token = Group::new(
						match p {
							')' => Delimiter::Parenthesis,
							'}' => Delimiter::Brace,
							']' => Delimiter::Bracket,
							_ => Delimiter::None,
						},
						unfold_tree(capture.drain(..)),
					);
					let id =
						push_capture(&mut captures_dedup, &mut captures, TokenTree::Group(token));
					source.extend_from_slice(id.as_bytes());
					prev_line = span.line();
					prev_column = span.column();
					prev_mode = PrevMode::Separate;
					state = State::Regular;
				},
				_ => {
					prev_column -= 1;
					capture.push(token);
				},
			},
			_ => capture.push(token),
		},
		State::SkipToken => {
			let span = token.span().end();
			prev_line = span.line();
			prev_column = span.column();
			prev_mode = PrevMode::Skip;
			state = State::Regular;
		},
		State::CrateLabel => match token {
			ref token @ TokenFlat::Punct(';', ..) => {
				let span = token.span().end();
				prev_line = span.line();
				prev_column = span.column();
				prev_mode = PrevMode::Skip;
				state = State::Regular;
				mlua = unfold_tree(capture.drain(..));
			},
			_ => capture.push(token),
		},
	});
	let source = TokenTree::Literal(Literal::byte_string(&source));
	let env_name = quote! { env };
	let (bound, env, value) = if captures.is_empty() {
		(quote! {}, quote! {}, quote! { None::<::std::convert::Infallible> })
	} else {
		let mut values = TokenStream::new();
		for (id, expr) in captures.into_iter() {
			let id = TokenTree::Literal(Literal::string(&id));
			values.extend(quote! {
				$env_name.raw_set($id, $expr)?;
			});
		}
		(
			quote! { : ::std::ops::FnOnce(&$mlua::Table) -> $mlua::Result<()> },
			quote! {
				fn environment(&self, lua: &$mlua::Lua) -> $mlua::Result<::std::option::Option<$mlua::Table>> {
					let globals = lua.globals();
					let meta = lua.create_table()?;
					meta.raw_set("__index", globals.clone())?;
					meta.raw_set("__newindex", globals)?;
					let env = lua.create_table()?;
					env.set_metatable(::std::option::Option::Some(meta))?;
					self.$env_name.take().expect("chunk with captures cannot be loaded twice")(&env)?;
					$mlua::Result::Ok(::std::option::Option::Some(env))
				}
			},
			quote! {
				Some(move |$env_name: &$mlua::Table| -> $mlua::Result<()> {
					$values
					Ok(())
				})
			},
		)
	};
	quote! {{
		struct Chunk2<T> {
			$env_name: ::std::cell::Cell<::std::option::Option<T>>
		}
		impl<T $bound> $mlua::chunk::AsChunk for Chunk2<T> {
			fn source<'src>(&self) -> ::std::io::Result<::std::borrow::Cow<'src, [u8]>> {
				::std::io::Result::Ok(::std::borrow::Cow::Borrowed($source))
			}
			$env
			fn name(&self) -> ::std::option::Option<::std::string::String> {
				::std::option::Option::Some(::std::string::String::from(::std::concat!("=[", ::std::module_path!(), "]")))
			}
			fn mode(&self) -> ::std::option::Option<$mlua::chunk::ChunkMode> {
				::std::option::Option::Some($mlua::chunk::ChunkMode::Text)
			}
		}
		Chunk2 {
			$env_name: ::std::cell::Cell::new($value)
		}
	}}
}

const ID_COUNTER: [u8; 63] = *b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_";

fn mangle_id(mut text: &[u8]) -> String {
	// 0..46 for repeat
	// 46..62 for single
	let mut out = "_RS".to_owned();
	while !text.is_empty() {
		// pull up to 45 [0-9A-ZA-Z_] characters
		let mut span_len = 45;
		for i in 0..45 {
			if i >= text.len() || !matches!(text[i], b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'_')
			{
				span_len = i;
				break;
			}
		}
		out.push(ID_COUNTER[span_len] as char);
		out.push_str(std::str::from_utf8(&text[0..span_len]).unwrap_or_else(|_| unreachable!()));
		text = &text[span_len..];
		while !matches!(text.first(), None | Some(b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'_')) {
			let ch = text[0];
			text = &text[1..];
			out.push(ID_COUNTER[((ch >> 4) + 46) as usize] as char);
			out.push(ID_COUNTER[((ch & 15) + 46) as usize] as char);
		}
	}
	out
}

fn counter_id(mut counter: usize) -> String {
	let mut out = "_RS_".to_owned();
	while counter > 0 {
		out.push(ID_COUNTER[counter % 63] as char);
		counter /= 63;
	}
	out
}

fn fold_tree(input: TokenStream, f: &mut impl FnMut(TokenFlat)) {
	let mut stack = Vec::new();
	let mut top = input.into_iter();
	loop {
		let Some(tk) = top.next() else {
			let Some((next, close)) = stack.pop() else {
				return;
			};
			f(close);
			top = next;
			continue;
		};
		match tk {
			TokenTree::Group(group) => {
				let (open, close) = match group.delimiter() {
					Delimiter::Parenthesis => ('(', ')'),
					Delimiter::Brace => ('{', '}'),
					Delimiter::Bracket => ('[', ']'),
					Delimiter::None => ('\x00', '\x01'),
				};
				f(TokenFlat::Punct(open, Spacing::Alone, group.span_open()));
				let close = TokenFlat::Punct(close, Spacing::Alone, group.span_close());
				stack.push((top, close));
				top = group.stream().into_iter();
			},
			TokenTree::Ident(v) => f(TokenFlat::Ident(v)),
			TokenTree::Literal(v) => f(TokenFlat::Literal(v)),
			TokenTree::Punct(v) => f(TokenFlat::Punct(v.as_char(), v.spacing(), v.span())),
		}
	}
}

fn unfold_tree(v: impl IntoIterator<Item = TokenFlat>) -> TokenStream {
	let mut stack = Vec::new();
	let mut top: TokenStream = TokenStream::new();
	for tk in v {
		match tk {
			TokenFlat::Punct(ch @ ('(' | '{' | '[' | '\x00'), _, span) => {
				stack.push((top, ch, span));
				top = TokenStream::new();
			},
			TokenFlat::Punct(close_ch @ (')' | '}' | ']' | '\x01'), _, close_span) => {
				let (next, open_ch, open_span) = stack.pop().expect("Too much closing");
				let mut group = Group::new(
					match (open_ch, close_ch) {
						('(', ')') => Delimiter::Parenthesis,
						('{', '}') => Delimiter::Brace,
						('[', ']') => Delimiter::Bracket,
						('\x00', '\x01') => Delimiter::None,
						_ => panic!("Mismatched braces"),
					},
					top,
				);
				group.set_span(open_span.join(close_span).unwrap());
				top = next;
				top.extend([TokenTree::Group(group)]);
			},
			TokenFlat::Punct(ch, spacing, span) => {
				let mut p = Punct::new(ch, spacing);
				p.set_span(span);
				top.extend([TokenTree::Punct(p)]);
			},
			TokenFlat::Literal(v) => top.extend([TokenTree::Literal(v)]),
			TokenFlat::Ident(v) => top.extend([TokenTree::Ident(v)]),
		}
	}
	if !stack.is_empty() {
		panic!("Not enough closing");
	}
	top
}
