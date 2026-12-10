#![expect(
	clippy::semicolon_outside_block,
	clippy::multiple_unsafe_ops_per_block,
	clippy::undocumented_unsafe_blocks,
	reason = "opengl"
)]
use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::ffi::{c_int, c_void};
use std::hash::Hash;
use std::ptr::null;
use std::time::{Duration, Instant};

use bytemuck::NoUninit;
use euclid::default::{Box2D, Point2D, Rotation2D, Size2D, Transform2D, Vector2D, Vector3D};
use glad_gl::gl;
use glfw::{Context, WindowEvent};
use guillotiere::{AllocId, AtlasAllocator, euclid};
use hashbrown::HashMap;
use mlua::ObjectLike;
use mlua_chunk2::chunk;

//#[derive(Debug, Clone, PartialEq, Eq, Hash)]
//struct ImageKey {
//	r#type: TypeId,
//	bytes: Vec<u8>,
//}

//impl ImageKey {
//	fn new(key: impl Any + NoUninit) -> Self {
//		Self { r#type: key.type_id(), bytes: bytemuck::bytes_of(&key).to_vec() }
//	}

//	fn from_bytes<T: ?Sized + Any>(bytes: impl Into<Vec<u8>>) -> Self {
//		Self { r#type: TypeId::of::<T>(), bytes: bytes.into() }
//	}
//}

//#[derive(Debug, Clone, Copy)]
//struct Image {
//	rect: Box2D<i32>,
//}

//impl Image {
//	pub fn size(&self) -> Size2D<i32> { self.rect.size() }
//}

//struct ImageData<'data> {
//	size: Size2D<i32>,
//	pixel: u32,
//	color: u32,
//	bytes: Cow<'data, [u8]>,
//}

//impl<'data> ImageData<'data> {
//	pub fn new(
//		size: Size2D<i32>,
//		pixel: u32,
//		color: u32,
//		bytes: impl Into<Cow<'data, [u8]>>,
//	) -> Self {
//		let bytes = bytes.into();
//		Self { size, pixel, color, bytes }
//	}
//}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Zeroable, bytemuck::Pod)]
struct Vertex {
	uv: [f32; 2],
	rgba: [u8; 4],
	xy: [f32; 2],
	z: f32,
}
impl Default for Vertex {
	fn default() -> Self { Self { uv: [-1.0; 2], rgba: [255; 4], xy: [0.0; 2], z: 0.0 } }
}

//#[derive(Clone, Copy)]
//pub struct DrawRect {
//	// (x, y, u, v, r, g, b, a)
//	data: [Vertex; 4],
//}

//impl DrawRect {
//	fn new(rect: Box2D<f32>) -> Self {
//		Self {
//			data: [[rect.min.x, rect.min.y], [rect.max.x, rect.min.y], [rect.max.x, rect.max.y], [
//				rect.min.x, rect.max.y,
//			]]
//			.map(|pos| Vertex { uv: [0., 0.], color: [255; 4], pos, zero: 0.0 }),
//		}
//	}

//	fn image(mut self, image: Image) -> Self {
//		self.data[0].uv = [image.rect.min.x as f32, image.rect.min.y as f32];
//		self.data[1].uv = [image.rect.max.x as f32, image.rect.min.y as f32];
//		self.data[2].uv = [image.rect.max.x as f32, image.rect.max.y as f32];
//		self.data[3].uv = [image.rect.min.x as f32, image.rect.max.y as f32];
//		self
//	}

//	fn transform(mut self, transform: Transform2D<f32>) -> Self {
//		for vertex in &mut self.data {
//			vertex.pos = transform.transform_point(Point2D::from(vertex.pos)).into();
//		}
//		self
//	}

//	fn color(mut self, raw: [u8; 4]) -> Self {
//		for vertex in &mut self.data {
//			vertex.color = raw;
//		}
//		self
//	}
//}

//pub struct DrawContext {
//	buffer: Vec<Vertex>,
//	screen: Size2D<f32>,
//	texture_size: i32,
//	allocator: AtlasAllocator,
//	images: HashMap<ImageKey, (u32, AllocId, Image)>,
//}

//const MAX_AGE: u32 = 64;

//#[derive(Clone, Copy, bytemuck::NoUninit)]
//#[repr(C)]
//struct WhitePixel;

//impl DrawContext {
//	fn start(&mut self, screen: Size2D<i32>) {
//		self.screen = Size2D::new(screen.width as f32, screen.height as f32);
//		self.buffer.clear();
//		self.images.retain(|_, (age, alloc, _)| {
//			*age += 1;
//			if *age >= MAX_AGE {
//				self.allocator.deallocate(*alloc);
//				false
//			} else {
//				true
//			}
//		});
//	}

//	// TODO: all of this can be done with gl matrices
//	//fn point(&mut self, pos: Point2D<f32>, uv: Point2D<i32>, color: Vector4D<f32>) {
//	//	// 0 to screen.width → -1 to 1 / 1 to -1
//	//	let pos = Point2D::new(
//	//		(pos.x / self.screen.width) * 2.0 - 1.0,
//	//		(pos.y / self.screen.height) * -2.0 + 1.0,
//	//	);
//	//	// 0 to texture_size → 0 to 1
//	//	let tz = self.texture_size as f32;
//	//	let uv = Point2D::new(uv.x as f32 / tz, uv.y as f32 / tz);
//	//	self.buffer.push([pos.x, pos.y, uv.x, uv.y, color.x, color.y, color.z, color.w]);
//	//}

//	pub fn image<'data>(
//		&mut self,
//		key: ImageKey,
//		data: impl FnOnce() -> ImageData<'data>,
//	) -> Image {
//		// TODO: 1 pixel right/bottom padding
//		let entry = self.images.entry(key).or_insert_with(|| {
//			let data = data();
//			// TODO: if allocation fails, grow and try again (actually it does need two textures to do right?)
//			let space = self.allocator.allocate(data.size).expect("image full!");
//			let rect = space.rectangle;
//			let bytes_per_pixel = match data.pixel {
//				gl::LUMINANCE => 1,
//				gl::RGBA => 4,
//				pixel => unimplemented!("pixel format {pixel:?}"),
//			} * match data.color {
//				gl::UNSIGNED_BYTE => 1,
//				gl::FLOAT => 4,
//				color => unimplemented!("color type {color:?}"),
//			};
//			assert_eq!(
//				rect.area() as usize * bytes_per_pixel,
//				data.bytes.len(),
//				"data length mismatch"
//			);
//			unsafe {
//				gl::TexSubImage2D(
//					gl::TEXTURE_2D,
//					0,
//					rect.min.x,
//					rect.min.y,
//					rect.width(),
//					rect.height(),
//					data.pixel,
//					data.color,
//					data.bytes.as_ptr().cast(),
//				);
//			}
//			(0, space.id, Image { rect })
//		});
//		entry.0 = 0;
//		entry.2
//	}

//	pub fn white(&mut self) -> Image {
//		// TODO: white image needs to be 3x3 for scaling artifacts?
//		self.image(ImageKey::new(WhitePixel), || {
//			ImageData::new(Size2D::splat(1), gl::LUMINANCE, gl::UNSIGNED_BYTE, &[255])
//		})
//	}

//	pub fn rect(&mut self, rect: DrawRect) { self.buffer.extend_from_slice(&rect.data); }

//	//// TODO: i also need to be able to render rects with rotations
//	//// some kind of attribute system would be best for this? (e.g. struct DrawRect with Default)
//	//pub fn rect_color(&mut self, rect: Box2D<f32>, color: Vector4D<f32>) {
//	//	let image = ;
//	//	self.point(Point2D::new(rect.min.x, rect.min.y), Point2D::new(0, 0), color);
//	//	self.point(Point2D::new(rect.max.x, rect.min.y), Point2D::new(1, 0), color);
//	//	self.point(Point2D::new(rect.max.x, rect.max.y), Point2D::new(1, 1), color);
//	//	self.point(Point2D::new(rect.min.x, rect.max.y), Point2D::new(0, 1), color);
//	//}
//}

extern "system" fn on_debug_message(
	source: u32,
	r#type: u32,
	id: u32,
	severity: u32,
	length: i32,
	message: *const i8,
	_: *mut c_void,
) {
	let source = match source {
		gl::DEBUG_SOURCE_API => "API",
		gl::DEBUG_SOURCE_WINDOW_SYSTEM => "WINDOW_SYSTEM",
		gl::DEBUG_SOURCE_SHADER_COMPILER => "SHADER_COMPILER",
		gl::DEBUG_SOURCE_THIRD_PARTY => "THIRD_PARTY",
		gl::DEBUG_SOURCE_APPLICATION => "APPLICATION",
		_ => "?",
	};
	let r#type = match r#type {
		gl::DEBUG_TYPE_ERROR => "ERROR",
		gl::DEBUG_TYPE_DEPRECATED_BEHAVIOR => "DEPRECATED_BEHAVIOR",
		gl::DEBUG_TYPE_UNDEFINED_BEHAVIOR => "UNDEFINED_BEHAVIOR",
		gl::DEBUG_TYPE_PORTABILITY => "PORTABILITY",
		gl::DEBUG_TYPE_PERFORMANCE => "PERFORMANCE",
		gl::DEBUG_TYPE_MARKER => "MARKER",
		gl::DEBUG_TYPE_PUSH_GROUP => "PUSH_GROUP",
		gl::DEBUG_TYPE_POP_GROUP => "POP_GROUP",
		_ => "?",
	};
	let severity = match severity {
		gl::DEBUG_SEVERITY_HIGH => "HIGH",
		gl::DEBUG_SEVERITY_MEDIUM => "MEDIUM",
		gl::DEBUG_SEVERITY_LOW => "LOW",
		gl::DEBUG_SEVERITY_NOTIFICATION => "NOTIFICATION",
		_ => "?",
	};
	let message = String::from_utf8_lossy(unsafe {
		std::slice::from_raw_parts(message.cast(), length as usize)
	});
	println!("GL[s={source} t={type} l={severity} i={id}] {message}");
}

// reimplement in lua? just some way around the inconvenience of copying data
pub struct RenderRect {
	data: [Vertex; 4],
}

impl mlua::UserData for RenderRect {
	fn add_fields<F: mlua::UserDataFields<Self>>(fields: &mut F) {
		// unchecked axis-aligned position
		fields.add_field_method_get("rect", |lua, this| {
			let table = lua.create_table_with_capacity(0, 4)?;
			let xy = this.data[0].xy;
			let wh = this.data[2].xy;
			table.raw_set("x", xy[0])?;
			table.raw_set("y", xy[1])?;
			table.raw_set("w", wh[0] - xy[0])?;
			table.raw_set("h", wh[1] - xy[1])?;
			Ok(table)
		});
		fields.add_field_method_set("rect", |_, this, table: mlua::Table| {
			let xy = this.data[0].xy;
			let wh = this.data[2].xy;
			let left = table.raw_get::<Option<f32>>("x")?.unwrap_or(xy[0]);
			let top = table.raw_get::<Option<f32>>("y")?.unwrap_or(xy[1]);
			let width = table.raw_get::<Option<f32>>("w")?.unwrap_or_else(|| wh[0] - xy[0]);
			let height = table.raw_get::<Option<f32>>("h")?.unwrap_or_else(|| wh[1] - xy[1]);
			let bottom = top + height;
			let right = left + width;
			this.data[0].xy = [left, top];
			this.data[1].xy = [right, top];
			this.data[2].xy = [right, bottom];
			this.data[3].xy = [left, bottom];
			Ok(())
		});
		// solid color
		fields.add_field_method_set("c", |_, this, argb: u32| {
			let [b, g, r, a] = argb.to_le_bytes();
			let rgba = [r, g, b, a];
			for vertex in &mut this.data {
				vertex.rgba = rgba;
			}
			Ok(())
		});
		// uv rect
		fields.add_field_method_get("uv", |lua, this| {
			let table = lua.create_table_with_capacity(0, 4)?;
			let xy = this.data[0].uv;
			let wh = this.data[2].uv;
			table.raw_set("x", xy[0])?;
			table.raw_set("y", xy[1])?;
			table.raw_set("w", wh[0] - xy[0])?;
			table.raw_set("h", wh[1] - xy[1])?;
			Ok(table)
		});
		fields.add_field_method_set("uv", |_, this, table: mlua::Table| {
			let xy = this.data[0].uv;
			let wh = this.data[2].uv;
			let left = table.raw_get::<Option<f32>>("x")?.unwrap_or(xy[0]);
			let top = table.raw_get::<Option<f32>>("y")?.unwrap_or(xy[1]);
			let width = table.raw_get::<Option<f32>>("w")?.unwrap_or_else(|| wh[0] - xy[0]);
			let height = table.raw_get::<Option<f32>>("h")?.unwrap_or_else(|| wh[1] - xy[1]);
			let bottom = top + height;
			let right = left + width;
			this.data[0].uv = [left, top];
			this.data[1].uv = [right, top];
			this.data[2].uv = [right, bottom];
			this.data[3].uv = [left, bottom];
			Ok(())
		});
	}

	fn add_methods<M: mlua::UserDataMethods<Self>>(methods: &mut M) {
		methods.add_meta_method(mlua::MetaMethod::Index, |lua, this, index: isize| {
			if let Some(vertex) =
				usize::try_from(index - 1).ok().and_then(|index| this.data.get(index))
			{
				let table = lua.create_table_with_capacity(0, 5)?;
				table.raw_set("u", vertex.uv[0])?;
				table.raw_set("v", vertex.uv[1])?;
				table.raw_set("x", vertex.xy[0])?;
				table.raw_set("y", vertex.xy[1])?;
				let [r, g, b, a] = vertex.rgba;
				table.raw_set("c", u32::from_le_bytes([b, g, r, a]))?;
				Ok(Some(table))
			} else {
				Ok(None)
			}
		});
		methods.add_meta_method_mut(
			mlua::MetaMethod::NewIndex,
			|_, this, (index, table): (isize, mlua::Table)| {
				if let Some(vertex) =
					usize::try_from(index - 1).ok().and_then(|index| this.data.get_mut(index))
				{
					vertex.uv = [
						table.raw_get::<Option<f32>>("u")?.unwrap_or(vertex.uv[0]),
						table.raw_get::<Option<f32>>("v")?.unwrap_or(vertex.uv[1]),
					];
					vertex.xy = [
						table.raw_get::<Option<f32>>("x")?.unwrap_or(vertex.xy[0]),
						table.raw_get::<Option<f32>>("y")?.unwrap_or(vertex.xy[1]),
					];
					if let Some(argb) = table.raw_get::<Option<u32>>("c")? {
						let [b, g, r, a] = argb.to_le_bytes();
						vertex.rgba = [r, g, b, a];
					}
				}
				Ok(())
			},
		);
		methods.add_meta_method(mlua::MetaMethod::Add, |_, this, offset: mlua::Table| {
			let x = offset.raw_get::<Option<f32>>("x")?.unwrap_or(0.0);
			let y = offset.raw_get::<Option<f32>>("y")?.unwrap_or(0.0);
			Ok(Self {
				data: this
					.data
					.map(|vertex| Vertex { xy: [vertex.xy[0] + x, vertex.xy[1] + y], ..vertex }),
			})
		});
		methods.add_meta_method(mlua::MetaMethod::Mul, |_, this, offset: mlua::Table| {
			let x = offset.raw_get::<Option<f32>>("x")?.unwrap_or(0.0);
			let y = offset.raw_get::<Option<f32>>("y")?.unwrap_or(0.0);
			Ok(Self {
				data: this
					.data
					.map(|vertex| Vertex { xy: [vertex.xy[0] * x, vertex.xy[1] * y], ..vertex }),
			})
		});
		methods.add_meta_method(mlua::MetaMethod::Pow, |_, this, angle: f32| {
			let rotation = Rotation2D::radians(angle);
			Ok(Self {
				data: this.data.map(|vertex| Vertex {
					xy: rotation.transform_point(vertex.xy.into()).into(),
					..vertex
				}),
			})
		});
	}
}

impl mlua::FromLua for RenderRect {
	fn from_lua(value: mlua::Value, lua: &mlua::Lua) -> mlua::Result<Self> {
		let userdata = mlua::AnyUserData::from_lua(value, lua)?;
		let borrow = userdata.borrow::<Self>()?;
		Ok(Self { data: borrow.data })
	}
}

pub struct RenderList {
	data: Vec<[Vertex; 4]>,
	//tokens: HashSet<ImageToken>,
}

impl mlua::UserData for RenderList {
	fn add_methods<M: mlua::UserDataMethods<Self>>(methods: &mut M) {
		methods.add_meta_method(mlua::MetaMethod::Len, |_, this, ()| Ok(this.data.len()));
		methods.add_meta_method(mlua::MetaMethod::Index, |_, this, index: isize| {
			if let Some(&data) =
				usize::try_from(index - 1).ok().and_then(|index| this.data.get(index))
			{
				Ok(Some(RenderRect { data }))
			} else {
				Ok(None)
			}
		});
		// does not allow extending / contracting the list
		methods.add_meta_method_mut(
			mlua::MetaMethod::NewIndex,
			|_, this, (index, value): (isize, RenderRect)| {
				if let Some(data) =
					usize::try_from(index - 1).ok().and_then(|index| this.data.get_mut(index))
				{
					*data = value.data;
				}
				Ok(())
			},
		);
		methods.add_meta_method(mlua::MetaMethod::Add, |_, this, other: mlua::AnyUserData| {
			let other = other.borrow::<Self>()?;
			let mut data = Vec::with_capacity(this.data.len() + other.data.len());
			data.extend_from_slice(&this.data);
			data.extend_from_slice(&other.data);
			// TODO: merge token sets
			Ok(Self { data })
		});
		methods.add_function("new", |_, ()| Ok(Self { data: Vec::new() }));
		//methods.add_function("rect", |_, ()| Ok(Self { data: vec![[Vertex::default(); 4]] }));
		methods.add_function("solid", |lua, rect: mlua::Table| {
			let list = lua.pack(Self { data: vec![[Vertex::default(); 4]] })?;
			let list_rect = list.as_userdata().unwrap();
			let inner_rect = list_rect.get::<mlua::AnyUserData>(1)?;
			inner_rect.set("rect", rect)?;
			list_rect.set(1, inner_rect)?;
			Ok(list)
		});
	}
}

pub fn load(lua: &mlua::Lua) -> mlua::Result<()> {
	lua.globals().raw_set("renderlist", lua.create_proxy::<RenderList>()?)?;
	Ok(())
}

pub fn run(callback: mlua::Function) {
	unsafe fn string_hint(hint: c_int, value: Option<&str>) {
		let value = value.unwrap_or_default();
		unsafe { glfw::with_c_str(value, |value| glfw::ffi::glfwWindowHintString(hint, value)) }
	}
	let mut glfw = glfw::init(glfw::fail_on_errors).unwrap();

	glfw.window_hint(glfw::WindowHint::ContextVersion(2, 1));
	unsafe { string_hint(glfw::ffi::GLFW_WAYLAND_APP_ID, Some("hyperclock")) };
	let (mut window, events) =
		glfw.create_window(1280, 800, "hyperclock", glfw::WindowMode::Windowed).unwrap();

	// use _polling functions to get raw input
	window.set_key_polling(true);
	window.make_current();

	gl::load(|e| glfw.get_proc_address_raw(e).unwrap() as *const c_void);
	glfw.set_swap_interval(glfw::SwapInterval::Sync(1));

	let mut vbo = 0;
	let mut texture = 0;
	let texture_size = 4096;
	unsafe {
		gl::Enable(gl::DEBUG_OUTPUT);
		gl::DebugMessageCallback(on_debug_message, 0 as *const _);
		gl::ClearColor(0.0, 0.0, 0.0, 1.0);
		gl::GenBuffers(1, &raw mut vbo);
		gl::BindBuffer(gl::ARRAY_BUFFER, vbo);
		//gl::GenTextures(2, (&raw mut textures).cast());
		gl::GenTextures(1, &raw mut texture);
		gl::BindTexture(gl::TEXTURE_2D, texture);
		gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as i32);
		gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as i32);
		gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_BORDER as i32);
		gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_BORDER as i32);
		gl::TexParameterfv(gl::TEXTURE_2D, gl::TEXTURE_BORDER_COLOR, [1.0; 4].as_ptr());
		gl::TexImage2D(
			gl::TEXTURE_2D,
			0,
			gl::RGBA as i32,
			texture_size,
			texture_size,
			0,
			gl::RGBA,
			gl::UNSIGNED_BYTE,
			0 as *const _,
		);
		gl::Enable(gl::TEXTURE_2D);
		gl::InterleavedArrays(gl::T2F_C4UB_V3F, 0, null());
	};

	//let mut dc = DrawContext {
	//	buffer: Vec::new(),
	//	screen: Size2D::default(),
	//	texture_size,
	//	allocator: AtlasAllocator::new(Size2D::splat(texture_size)),
	//	images: HashMap::default(),
	//};

	//window.set_cursor_mode(glfw::CursorMode::Disabled);

	//let mut atlas_pos = Point2D::new(0.0, 0.0);
	//let mut atlas_size = 256.0;
	//let mut prev_cursor_pos = Point2D::new(0.0, 0.0);
	//let mut next_second = Instant::now() + Duration::from_secs(1);
	//let mut frames = 0_usize;
	while !window.should_close() {
		glfw.poll_events();
		for (_, event) in glfw::flush_messages(&events) {
			match dbg!(event) {
				//glfw::WindowEvent::Key(glfw::Key::Minus, _, glfw::Action::Press, _) => {
				//	atlas_size /= 2.0;
				//},
				//glfw::WindowEvent::Key(glfw::Key::Equal, _, glfw::Action::Press, _) => {
				//	atlas_size *= 2.0;
				//},
				_ => {},
			}
		}
		//if Instant::now() >= next_second {
		//	next_second += Duration::from_secs(1);
		//	println!("fps {frames}");
		//	frames = 0;
		//}
		//frames += 1;
		//let (mx, my) = window.get_cursor_pos();
		//let pos = Point2D::new(mx as f32, my as f32);
		//if window.get_mouse_button(glfw::MouseButtonLeft) == glfw::Action::Press {
		//	atlas_pos += pos - prev_cursor_pos;
		//}
		//prev_cursor_pos = pos;

		let (w, h) = window.get_size();
		unsafe {
			gl::Viewport(0, 0, w, h);
			gl::MatrixMode(gl::MODELVIEW);
			gl::LoadIdentity();
			gl::Translatef(-1.0, 1.0, 0.0);
			gl::Scalef(2.0 / w as f32, -2.0 / h as f32, 1.0);
		}
		//dc.start(Size2D::new(w, h));
		// TODO: do drawing here
		//dc.rect_color(
		//	Box2D::from_origin_and_size(Point2D::new(100.0, 0.0), Size2D::new(128.0, 88.0)),
		//	Vector3D::new(0.0, 1.0, 0.0),
		//);
		//dc.rect_color(
		//	Box2D::from_origin_and_size(Point2D::new(0.0, 0.0), Size2D::new(128.0, 48.0)),
		//	Vector3D::new(1.0, 0.0, 0.0),
		//);
		//dc.rect_color(
		//	Box2D::from_origin_and_size(Point2D::new(64.0, 64.0), Size2D::new(128.0, 128.0)),
		//	Vector3D::new(1.0, 1.0, 1.0),
		//);
		//dc.rect_color(
		//	Box2D::from_origin_and_size(Point2D::new(0.0, 100.0), Size2D::new(68.0, 128.0)),
		//	Vector3D::new(0.0, 0.0, 1.0),
		//);
		//dc.rect_color(
		//	Box2D::from_origin_and_size(Point2D::new(140.0, 160.0), Size2D::new(116.0, 96.0)),
		//	Vector3D::new(1.0, 0.0, 1.0),
		//);

		//dc.rect_color(
		//	Box2D::from_origin_and_size(atlas_pos, Size2D::splat(8.0 + atlas_size)),
		//	Vector3D::one(),
		//);
		//dc.point(atlas_pos + Size2D::new(4.0, 4.0), Point2D::new(0, 0), Vector3D::one());
		//dc.point(
		//	atlas_pos + Size2D::new(4.0 + atlas_size, 4.0),
		//	Point2D::new(texture_size, 0),
		//	Vector3D::one(),
		//);
		//dc.point(
		//	atlas_pos + Size2D::new(4.0 + atlas_size, 4.0 + atlas_size),
		//	Point2D::new(texture_size, texture_size),
		//	Vector3D::one(),
		//);
		//dc.point(
		//	atlas_pos + Size2D::new(4.0, 4.0 + atlas_size),
		//	Point2D::new(0, texture_size),
		//	Vector3D::one(),
		//);
		//const COLOR_PALETTE: &[Vector3D<f32>] = &[
		//	Vector3D::new(0.5, 0.0, 0.0),
		//	Vector3D::new(0.0, 0.5, 0.0),
		//	Vector3D::new(0.0, 0.0, 0.5),
		//];
		//let mut rects = Vec::new();
		//dc.allocator.for_each_free_rectangle(|rect| {
		//	rects.push(*rect);
		//});
		//for (rect, color) in rects.into_iter().zip(COLOR_PALETTE.iter().cycle()) {
		//	let scale = atlas_size / dc.texture_size as f32;
		//	dc.rect_color(
		//		rect.cast::<f32>()
		//			.scale(scale, scale)
		//			.translate((atlas_pos + Size2D::splat(4.0)).to_vector()),
		//		*color,
		//	);
		//}

		//println!("{:?}", dc.buffer);
		match callback.call::<mlua::AnyUserData>(()).and_then(|data| data.borrow::<RenderList>()) {
			Ok(list) => unsafe {
				let data = bytemuck::cast_slice::<_, u8>(&list.data);
				gl::Clear(gl::COLOR_BUFFER_BIT);
				gl::BufferData(
					gl::ARRAY_BUFFER,
					data.len() as isize,
					data.as_ptr().cast(),
					gl::DYNAMIC_DRAW,
				);
				gl::DrawArrays(gl::QUADS, 0, list.data.len() as i32 * 4);
			},
			Err(error) => {
				println!("Error: {error}");
			},
		}

		window.swap_buffers();
	}
}
