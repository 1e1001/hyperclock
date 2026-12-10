local function set_c(rect, n, c)
	local vertex = rect[n]
	vertex.c = c
	rect[n] = vertex
end

local angle = 0

local function build_rect(rotation)
	local list = renderlist.solid { x = 0, y = 0, w = 800, h = 800}
	local rect = list[1]
	set_c(rect, 1, 0x7FFF0000)
	set_c(rect, 2, 0x7F00FF00)
	set_c(rect, 3, 0x7F0000FF)
	set_c(rect, 4, 0x7FFF00FF)
	list[1] = ((rect + {x = -400, y = -400}) ^ rotation) + {x = 400 + (1280-800) / 2, y = 400}
	return list
end

return function()
	local list = build_rect(math.sin(angle) / 5) + build_rect(math.sin(angle + 1) / 5 + 1) + build_rect(math.sin(angle + 2) / 5 + 2)
	angle = angle + 0.03
	return list
end
