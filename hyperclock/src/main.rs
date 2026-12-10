/* giant wall of text

ok a few things are needed to design v5 properly

1. what is the actual purpose of this

at minimum: idle information display for my room
	it should always display the current datetime (+ realtime indicator)
	optional info:
		iso week date
		.beat time
		timezone
			(no other timezones yet, that can be converted manually from local time)

		interactive timekeeping
			time since/until a specific timestamp (e.g. my old timer)
			port android's alarm capabilities to the clock?
				since i'm running realtime anyways, it's not much performance drop

		weather (.gov)

visual style should be extremely minimal
	just colored text on solid bg

idea:
	information is split into named panels
		settings menu has ordered list of panels with options
		each panel is one line tall, however wide it wants to be
			no vertical split anymore
				actually then how do i do month/weekday name highlights
			font weight tries is an affine relation of text size ("try to preserve relative stroke, but only somewhat")

		panels should be labelled with their names
			vertical on the left?
		configurable/auto-generated short aliases (how do alt-menus generate these?)
			when filter exactly equals this alias, it gets prioritized

	some panels are pinned (date / time)
		positioned at either the top or bottom (per-panel setting)
		these are scaled up to take the entire width
		option to have fixed panel height (based on character size) + 9-way alignment settings
	other panels marquee along the bottom
		number of rows configurable, panels evenly scaled for height
			maybe try to force rows to not align / have chaotic pattern
		but can be manually moved with input
			"scrolling" by capturing mouse input for easy access
	the rest are hidden until searched for
		type text to filter them (sorted by match)

language interactions / web and native support
	what would i need web support for
		like if i'm pulling this up on my phone for the weather?
			it'd be annoying to setup everything

	unhypering the clock?
		it's neither hyper nor clock now


rendering tech:

parley for layout, swash for rendering
	font cache key == arc ptr address

lua scripting for layout generation!
	i could do some other language but mlua is fine enough for scripting
	i will need to make lua bindings to parlay lol

	do i also need to bind my input data? needs polling async / worker thread
	double-check that mlua properly collects/drops userdata

e.g. time formatting:
	(time) => { year = time.year, month = time.month, day = time.day, weekday = time.weekday }


	(time, rect)
	local inner_layout = text_layout.new(rect.h / 2, 1)
	inner_layout:add { WEEKDAYS[time.weekday] .. "\n" .. MONTHS[time.month] }
	local inner_built = inner_layout:build()
	local outer_layout = text_layout.new(rect.h, 1)
	outer_layout:add { ("%04d"):format(time.year) }
	outer_layout:add { ":", color = "red" }
	outer_layout:add { ("%02d"):format(time.month) }
	outer_layout:add { ":", color = "red" }
	outer_layout:add { ("%02d"):format(time.day) }
	outer_layout:add { ":", color = "red" }
	outer_layout:add_box(inner_build)
	local outer_built = outer_layout:build()
	ctx:draw_layout(outer_built, rect)
	ctx:draw_layout(inner_built, outer_built.box[1]:offset(rect))

for another project:
	"layer ecs"
	typemap where each value is dyn Any + Layer

	layers have order between them
		before/after clauses
			shuffle unspecified order in debug builds
		some central per-layer ordering?

	alternatively, layers are unordered but can submit ordered processing steps

for this, everything is a "window" which impl a trait
	windows have a title on the left-hand side, rendered by the wm
	three window placements
		static
			user-defined order
			pinned to top/bottom of screen, with a static size
		scrolling
			randomized order? how does that interact with scrolling
			takes up the non-static space, has a passive amount of horizontal scroll which can also be manually adjusted
		overlay
			full-screen ui? or more like a window manager?
			tabbed keyboard-driven menu

system for caching layout with identical text?
	no historical cache like atlas, just previous/current

horizontal scaled text
	technically it'll be rendered as vertically scaled text for performance
	use for window titles, and some body cells

	vertically stack/scale numbers for flippy clock effect?

silly arcadelike test screens
	visual log output
	gradient rectangle (spinning?)
	nanoscale

another interesting thing to consider is data sources, including mock data for testing visual layout.
	time
	timezone
	weather
	calendar / reminders (icloud or google?)
	clock uptime


design lua apis
	rect:
		{ x = 1, y = 2, w = 3, h = 4}
			fields can be omitted to create points, vectors, or extents
	renderlist: set of rects to render
		userdata of a vertex buffer
		should be easy to concatenate and transform
		and easy to individually manipulate (indexing operations create / consume lua tables)
			is individual manipulation on vertices or rects?
			i want easily get measurements from individual rects
			but also possibility to rotate/flip rects
			difference between aabrlist and renderlist? too complicated…?
			or i accept that rotated rects give misleading metrics (easiest solution)
			don't want to accumulate precision loss during transformations (unlikely to be an issue)
		renderlist api handles image allocation/creation:
			white (oob UV)
			raw (0 - 1)
			font glyphs (swash)
			path object (zeno)

		how do uv coordinates + image allocation work + cross-frame persistence work
			renderlist keeps a set of image tokens
			while a token is live it counts as a per-frame use of the image
			renderlist api includes methods to create single-rect lists

			each rect is tagged with an image source
			when joining renderlists, image sources are deduplicated (stored by index)
			image source is only evaluated after the final renderlist?
				requires caching a lot of data in glyph keys
	system access apis
		_G.system - table full of methods, might be a userdata?
			time(), like os.time(), but
				returns js-like date (seconds + milliseconds)
				estimates time to end of frame, using stable deltatime
			deltatime()
				returns stable deltatime estimate
					maximum increase = current deltatime
					maximum decrease = half of new deltatime
			startup()
				returns `uptime -s` as a unix timestamp
			duration(start, end)
				takes two unix timestamps as inputs, returns { year, month, day, hour, min, sec } calendar-time difference between them
				algorithm:
					subday = (end - start) % 86400

					start_ymd = date(start)
					end_ymd = date(end - subday)

					years = end_ymd.year - start_ymd.year
					if start_ymd + years > end_ymd then years -= 1
					start_ymd += years

					months = end_ymd.year - start_ymd.year
					if start_ymd + months > end_ymd then months -= 1
					start_ymd += months

					days = (time(start) - time(end)) / 86400

			http { method, uri, body, bodyjson, json, ... }
				returns { done = false } table, starts http request in background thread
				when complete, table becomes { done = true, error = "", ...response }

	extra utilities (2);
		table.merge([recursive], ...)
			returns new table taking keys from tables in ..., right-most table wins
			if recursive == true, overwriting a table with a table instead recursively merges
		set(...)
			create a set (table of [key] = true)
		set.whatever methods on sets?

lifecycle:
	create all the contexts
	run lua init chunk
		returns a per-frame closure
			function(input) -> renderlist
	run all lua files in script/ directory
	every frame:
		collect events into object
			mouse/keyboard input
			window size / quit
		run per-frame closure
		render final list

*/

use mlua::Lua;
use mlua_chunk2::chunk;

mod render;
mod wm;

fn main() {
	let lua = Lua::new();
	render::load(&lua).unwrap();
	let callback = lua
		.load(chunk! {
			print(_VERSION)
			function set(...)
				local result = {}
				local packed = table.pack(...)
				for i = 1, #packed.n do
					result[packed[i]] = true
				end
				return result
			end
			package.path = "script/?.lua"
			return require "main"
		})
		.eval::<mlua::Function>()
		.unwrap();

	render::run(callback);
}
