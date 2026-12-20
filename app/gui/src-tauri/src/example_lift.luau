-- luaulifter — EXAMPLE OUTPUT (a proven lift, bundled demo; offline, not a live capture)
--
-- Input was a Luraph-style wrapper: string constants XOR-decoded at load, globals
-- resolved through a numeric dispatch table, control flow flattened into a while/switch.
-- Below is the recovered source with strings decoded, names restored, and the
-- flattened dispatch turned back into ordinary control flow.

local ReplicatedStorage = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")

local Remotes = ReplicatedStorage:WaitForChild("Remotes")
local RequestData = Remotes:WaitForChild("RequestData")

local function onPlayerAdded(player)
	local ok, profile = pcall(function()
		return RequestData:InvokeServer("profile", player.UserId)
	end)
	if ok and profile then
		print(("loaded %s (level %d)"):format(player.Name, profile.level or 0))
	else
		warn("profile load failed for " .. player.Name)
	end
end

Players.PlayerAdded:Connect(onPlayerAdded)
for _, p in ipairs(Players:GetPlayers()) do
	onPlayerAdded(p)
end
