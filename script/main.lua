function set_c(rect, n, c)
	local vertex = rect[n]
	vertex.c = c
	rect[n] = vertex
end

local angle = 0

return function()
	local list = renderlist.solid { x = 0, y = 0, w = 1280, h = 800}
	local rect = list[1]
	set_c(rect, 1, 0xFFFF0000)
	set_c(rect, 2, 0xFF00FF00)
	set_c(rect, 3, 0xFF0000FF)
	set_c(rect, 4, 0xFFFF00FF)
	list[1] = ((rect + {x = -640, y = -400}) ^ (math.sin(angle) / 5)) + {x = 640, y = 400}
	angle = angle + 0.03
	return list
end
