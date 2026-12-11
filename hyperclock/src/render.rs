#![expect(
	clippy::multiple_unsafe_ops_per_block,
	clippy::undocumented_unsafe_blocks,
	reason = "opengl"
)]

use std::ffi::c_void;
use std::num::NonZeroU32;

use euclid::default::Rotation2D;
use glad_gl::gl;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{
	ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext,
};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use mlua::ObjectLike;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Fullscreen, Window, WindowId};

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
	// replace with raw vertexdata (newindex = merge) and allow mutating transformation on renderlists (via methods)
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

struct App {
	system: mlua::AnyUserData,
	callback: mlua::Function,
	window: Window,
	size: PhysicalSize<u32>,
	gl_surface: Surface<WindowSurface>,
	gl_context: PossiblyCurrentContext,
}
impl App {
	fn try_frame(&self) -> mlua::Result<mlua::UserDataRef<RenderList>> {
		self.system.call_method::<()>("_tick", (self.size.width, self.size.height))?;
		self.callback.call::<mlua::AnyUserData>(())?.borrow()
	}
}
impl ApplicationHandler for App {
	fn window_event(
		&mut self,
		event_loop: &ActiveEventLoop,
		_window_id: WindowId,
		event: WindowEvent,
	) {
		match event {
			WindowEvent::CloseRequested => {
				event_loop.exit();
			},
			WindowEvent::Resized(size) => unsafe {
				// no clue why this one breaks it
				//gl::Viewport(0, 0, size.width as i32, size.height as i32);
				gl::LoadIdentity();
				gl::Translatef(-1.0, 1.0, 0.0);
				gl::Scalef(2.0 / size.width as f32, -2.0 / size.height as f32, 1.0);
				self.size = size;
			},
			WindowEvent::RedrawRequested => {
				match self.try_frame() {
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
				self.gl_surface.swap_buffers(&self.gl_context).unwrap();
				self.window.request_redraw();
			},
			_ => (),
		}
	}

	fn resumed(&mut self, _event_loop: &winit::event_loop::ActiveEventLoop) {}
}

pub fn run(system: mlua::AnyUserData, callback: mlua::Function) {
	// window creation
	let event_loop = EventLoop::builder().build().unwrap();
	// TODO: auto-detect size or use exclusive fullscreen
	let mut window_builder = Window::default_attributes()
		.with_title("hyperclock")
		.with_name("hyperclock", "")
		.with_inner_size(PhysicalSize::new(1280, 800));
	if std::env::args().find(|item| item == "big").is_some() {
		window_builder.fullscreen = Some(Fullscreen::Borderless(None));
	}
	let template = ConfigTemplateBuilder::new();
	let display_builder = DisplayBuilder::new().with_window_attributes(Some(window_builder));
	let (window, gl_config) = display_builder
		.build(&event_loop, template, |mut configs| configs.next().unwrap())
		.unwrap();
	let raw_window_handle =
		window.as_ref().and_then(|window| window.window_handle().map(Into::into).ok());
	let gl_display = gl_config.display();
	let context_attributes = ContextAttributesBuilder::new()
		.with_context_api(ContextApi::OpenGl(Some(glutin::context::Version::new(2, 1))))
		.build(raw_window_handle);
	let not_current_gl_context =
		unsafe { gl_display.create_context(&gl_config, &context_attributes) }.unwrap();
	let window = window.unwrap();
	let attrs = window.build_surface_attributes(Default::default()).unwrap();
	let gl_surface = unsafe { gl_display.create_window_surface(&gl_config, &attrs) }.unwrap();
	let gl_context = not_current_gl_context.make_current(&gl_surface).unwrap();
	gl::load(|s| gl_display.get_proc_address(s));
	gl_surface
		.set_swap_interval(&gl_context, SwapInterval::Wait(NonZeroU32::new(1).unwrap()))
		.unwrap();

	// GL init
	// TODO: according to spec i may not need to Gen these (do they conflict?)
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
		// no AA on target
		gl::Disable(gl::MULTISAMPLE);
		gl::Enable(gl::BLEND);
		gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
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
		gl::InterleavedArrays(gl::T2F_C4UB_V3F, 0, 0 as *const _);
		gl::MatrixMode(gl::MODELVIEW);
	};

	_ = event_loop.run_app(&mut App {
		system,
		callback,
		window,
		gl_surface,
		gl_context,
		size: PhysicalSize::new(1280, 800),
	});
}
