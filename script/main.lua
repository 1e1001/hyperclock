local function build_hand(size, color, rotation)
	local list = renderlist.solid(table.merge(size, {x = size.w / -2, y = -size.h, h = size.h + size.w / 2}))
	local rect = list[1]
	rect.c = color;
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

local sec_angle = 0
local min_angle = 0
local hour_angle = 0

return function()
	local time = os.date("*t", system.sec)

	if time.sec == 0 and sec_angle > 1 then sec_angle = sec_angle - math.tau end
	if time.min == 0 and min_angle > 1 then min_angle = min_angle - math.tau end
	if time.hour == 0 and hour_angle > 1 then hour_angle = hour_angle - math.tau end
	sec_angle = math.lerp(time.sec * math.tau / 60, sec_angle, math.exp(-5 * system.deltatime))
	min_angle = math.lerp(time.min * math.tau / 60, min_angle, math.exp(-5 * system.deltatime))
	hour_angle = math.lerp(time.hour * math.tau / 12, hour_angle, math.exp(-5 * system.deltatime))
	local list = build_hand({ w = 10, h = 300 }, 0x7FFF0000, sec_angle) + build_hand({ w = 15, h = 250 }, 0x7F00FF00, min_angle) + build_hand({ w = 20, h = 200 }, 0x7F0000FF, hour_angle)
	for i = 1, 12 do
		list = list + build_tick(320, { w = 10, h = 10 + i * 5 }, i * math.tau / 12)
	end

	local screen = system:size()
	local offset = {x = screen.w / 2, y = screen.h / 2}
	for i = 1, #list do
		local rect = list[i]
		list[i] = rect + offset
	end
	return list
end
