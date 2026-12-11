local function build_hand(size, color, rotation)
	local list = renderlist.solid(table.merge(size, {x = size.w / -2, y = -size.h, h = size.h + size.w / 2}))
	local rect = list[1]
	--rect.c = color;
	list[1] = rect ^ rotation
	return list
end

local function build_tick(offset, size, rotation)
	local list = renderlist.solid(table.merge(size, {x = size.w / -2, y = -offset - size.h}))
	local rect = list[1]
	rect.c = 0xFFFFFFFF;
	list[1] = rect ^ rotation
	return list
end

local toggle = false

return function()
	local time = (system.sec % 86400) + system.subsec
	local sec = time % 60
	time = time / 60
	local min = time % 60
	local hour = time / 60

	local tz = (os.date("*t", system.sec).hour - math.floor(hour)) % 24
	hour = (hour + tz) % 24

	sec_angle = sec * math.tau / 60
	min_angle = min * math.tau / 60
	hour_angle = hour * math.tau / 12
	local list = build_hand({ w = 20, h = 200 }, 0xFF0000FF, hour_angle) + build_hand({ w = 10, h = 250 }, 0xFF00FF00, min_angle) + build_hand({ w = 5, h = 300 }, 0xFFFF0000, sec_angle)
	for i = 1, 60 do
		list = list + build_tick(320, { w = 5, h = 10 }, i * math.tau / 60)
	end
	for i = 1, 12 do
		list = list + build_tick(320, { w = 15, h = 10 + i * 5 }, i * math.tau / 12)
	end

	local screen = system:size()
	local offset = {x = screen.w / 2, y = screen.h / 2}
	for i = 1, #list do
		local rect = list[i]
		list[i] = rect + offset
	end
	toggle = not toggle
	local toggle_y = 0
	if toggle then toggle_y = 10 end
	local reference_rect = renderlist.solid { x = 10, y = 0, w = 10, h = 20 }
	local reference_rect_rect = reference_rect[1]
	reference_rect_rect.c = 0xFFBCBCBC
	reference_rect[1] = reference_rect_rect
	list = list + renderlist.solid { x = 0, y = toggle_y, w = 10, h = 10 } + reference_rect
	return list
end
