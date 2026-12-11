use std::mem::take;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct System {
	// fps counting
	next_second: Instant,
	running_frames: usize,
	// smooth deltatime / rtc
	prev_start: Instant,
	scaled_dt: Duration,
	screen: (u32, u32),
	now_sec: usize,
	now_subsec: f64,
	now_dt: f64,
}

impl System {
	fn new() -> Self {
		let next_second = Instant::now() + Duration::from_secs(1);
		Self {
			next_second,
			running_frames: 0,
			prev_start: next_second,
			scaled_dt: Duration::ZERO,
			screen: (1280, 800),
			now_sec: 0,
			now_subsec: 0.0,
			now_dt: 0.0,
		}
	}
}

impl mlua::UserData for System {
	fn add_fields<F: mlua::UserDataFields<Self>>(fields: &mut F) {
		fields.add_field_method_get("sec", |_, this| Ok(this.now_sec));
		fields.add_field_method_get("subsec", |_, this| Ok(this.now_subsec));
		fields.add_field_method_get("deltatime", |_, this| Ok(this.now_dt));
	}

	fn add_methods<M: mlua::UserDataMethods<Self>>(methods: &mut M) {
		methods.add_method_mut("_tick", |_, this, screen: (u32, u32)| {
			let now = Instant::now();
			if now > this.next_second {
				this.next_second = now.max(this.next_second + Duration::from_secs(1));
				println!("{} fps", take(&mut this.running_frames));
			}
			this.running_frames += 1;
			// smooth deltatime
			let unscaled_dt = now - this.prev_start;
			this.scaled_dt = unscaled_dt.clamp(
				this.scaled_dt.saturating_sub(unscaled_dt / 2),
				this.scaled_dt + unscaled_dt / 2,
			);
			this.now_dt = unscaled_dt.as_secs_f64();
			this.prev_start = now;
			this.screen = screen;
			let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO)
				+ this.scaled_dt;
			this.now_sec = time.as_secs() as usize;
			this.now_subsec = time.subsec_nanos() as f64 / 1_000_000_000.0;
			Ok(())
		});
		methods.add_method("size", |lua, this, ()| {
			let table = lua.create_table_with_capacity(0, 2)?;
			table.raw_set("w", this.screen.0)?;
			table.raw_set("h", this.screen.1)?;
			Ok(table)
		});
	}
}

pub fn load(lua: &mlua::Lua) -> mlua::Result<mlua::AnyUserData> {
	lua.globals().raw_set("system", System::new())?;
	lua.globals().raw_get::<mlua::AnyUserData>("system")
}
