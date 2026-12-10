
print(_VERSION)
function set(...)
	local result = {}
	local packed = table.pack(...)
	for i = 1, packed.n do
		result[packed[i]] = true
	end
	return result
end
function table.merge(...)
	local args = table.pack(...)
	local start = 1
	if args[1] == true then
		local result = {}
		for i = 2, args.n do
			for k, v in pairs(args[i]) do
				if type(v) == "table" and type(result[k]) == "table" then
					result[k] = table.merge(true, result[k], v)
				else
					result[k] = v
				end
			end
		end
		return result
	elseif args[1] == false then
		start = 2
	end
	local result = {}
	for i = start, args.n do
		for k, v in pairs(args[i]) do
			result[k] = v
		end
	end
	return result
end

math.tau = 6.2831853071795864769
function math.lerp(a, b, t)
	return a * (1 - t) + b * t
end
package.path = "script/?.lua"
return require "main"
