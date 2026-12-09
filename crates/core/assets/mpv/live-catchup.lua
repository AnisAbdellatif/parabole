-- Keeps live streams tight to the live edge while adapting to server jitter to avoid stutters.
-- Options: --script-opts=live-catchup-<key>=<value>; the app sets live-catchup-live=yes per live file.
-- seek_margin must equal LIVE_EDGE_MARGIN_S and seek_margin + 0.5 must equal GO_LIVE_MIN_S in src/player/live.rs
local opts = {
    enabled = true,
    start_above = 1.2, stop_below = 0.7,
    min_speed = 1.04, max_speed = 1.45, speed_gain = 0.14, -- proportional catch-up ramp
    seek_above = 4.5, seek_margin = 0.4, seek_cooldown = 4,
    keyframe_seek_above = 8.0,                             -- huge backlogs jump to nearest keyframe for zero decode stall
    burst_after = 0.6, burst_window = 5, burst_above = 1.8, -- skip the provider's connect burst quickly
    jitter_step = 0.4, jitter_max = 2.0, jitter_decay_after = 20, jitter_decay_every = 10, jitter_decay_step = 0.25,
}
require("mp.options").read_options(opts, "live-catchup")

local live, catching, last_seek, loaded_at = false, nil, -math.huge, nil
local jitter_cushion, last_stall, last_decay = 0, -math.huge, -math.huge
-- per-file thresholds derived from live-catchup-ok (seconds behind that still count as live)
local th = { start = opts.start_above, stop = opts.stop_below, burst = opts.burst_above, seek = opts.seek_above }

local function quantize_speed(s)
    return math.floor(s * 50 + 0.5) / 50 -- 0.02x steps avoid spamming speed changes
end

local function set_catching(speed)
    local target = speed and quantize_speed(speed) or nil
    if target == catching then return end
    catching = target
    mp.set_property_number("speed", target or 1)
    mp.msg.info(target and string.format("live-catchup: speeding up to %.2fx", target) or "live-catchup: back at 1.0x")
end

-- seeking inside the demuxer cache is instant: no reconnect, no new burst
local function seek_to_edge(cache, force_exact)
    local edge = mp.get_property_number("demuxer-cache-time")
    if not edge then return false end
    local margin = opts.seek_margin + jitter_cushion * 0.5
    local target = math.max(0, edge - margin)
    local mode = (not force_exact and cache >= opts.keyframe_seek_above) and "absolute+keyframes" or "absolute+exact"
    last_seek = mp.get_time()
    mp.msg.info(string.format("live-catchup: %.1fs behind, seeking to edge (margin=%.2fs, %s)", cache, margin, mode))
    mp.commandv("seek", target, mode)
    set_catching(nil)
    return true
end

local function decay_jitter(now)
    if jitter_cushion <= 0 then return end
    if now - last_stall < opts.jitter_decay_after then return end
    if now - last_decay < opts.jitter_decay_every then return end
    last_decay = now
    jitter_cushion = math.max(0, jitter_cushion - opts.jitter_decay_step)
    mp.msg.info(string.format("live-catchup: stream stable, jitter cushion -> %.2fs", jitter_cushion))
end

-- mpv reports a (growing) duration for live HLS, so the app flags live files per file instead
local function update_live()
    local flags = mp.get_property_native("options/script-opts") or {}
    live = opts.enabled and flags["live-catchup-live"] == "yes"
    local ok = tonumber(flags["live-catchup-ok"]) or 1.5
    th = {
        start = ok,
        stop = math.max(ok - 0.5, 0.5),
        burst = math.max(ok, 1.2),
        seek = math.max(opts.seek_above, ok + 2.5),
    }
    loaded_at = live and mp.get_time() or nil
    jitter_cushion = 0
    last_stall = -math.huge
    last_decay = -math.huge
    if not live then set_catching(nil) end
end

local function on_cache(_, cache)
    -- paused: the cache keeps growing, and seeking now would blank the paused frame; resume re-checks below
    if not live or not cache or mp.get_property_bool("pause") then return end
    if mp.get_property_bool("paused-for-cache") then
        set_catching(nil)
        return
    end
    local now = mp.get_time()
    decay_jitter(now)

    local eff_stop = th.stop + jitter_cushion
    local eff_start = th.start + jitter_cushion
    local eff_seek = th.seek + jitter_cushion

    if loaded_at then
        local since = now - loaded_at
        if since > opts.burst_window then
            loaded_at = nil
        elseif since >= opts.burst_after and cache > th.burst + jitter_cushion then
            loaded_at = nil
            if seek_to_edge(cache, false) then return end
        end
    end
    -- a decoder (or provider burst) that can't keep up refills the cache at once: cooldown avoids black-frame loops
    if cache > eff_seek and now - last_seek >= opts.seek_cooldown and seek_to_edge(cache, false) then
        return
    end
    if cache > eff_start or (catching and cache >= eff_stop) then
        local excess = math.max(0, cache - eff_stop)
        local speed = math.min(opts.max_speed, math.max(opts.min_speed, opts.min_speed + excess * opts.speed_gain))
        set_catching(speed)
    elseif catching and cache < eff_stop then
        set_catching(nil)
    end
end

local function on_cache_stall(_, stalled)
    if not live then return end
    if stalled then
        last_stall = mp.get_time()
        last_decay = last_stall
        jitter_cushion = math.min(opts.jitter_max, jitter_cushion + opts.jitter_step)
        set_catching(nil)
        mp.msg.info(string.format("live-catchup: underrun detected, jitter cushion -> %.2fs", jitter_cushion))
    else
        -- Re-check immediately on recovery: if the server dumped a burst during the stall, snap back to live
        on_cache(nil, mp.get_property_number("demuxer-cache-duration"))
    end
end

-- Go live: seek to the edge when enough is buffered, else reconnect (replays the entry with its loadfile options)
mp.register_script_message("live-catchup-go-live", function()
    if not live then return end
    jitter_cushion = 0
    local cache = mp.get_property_number("demuxer-cache-duration")
    if cache and cache > opts.seek_margin + 0.5 then
        mp.set_property_bool("pause", false) -- a paused backlog is the common case: resume at the edge, don't reconnect
        if seek_to_edge(cache, true) then return end
    end
    mp.commandv("playlist-play-index", "current")
end)

mp.register_event("start-file", function()
    catching, last_seek, loaded_at = nil, -math.huge, nil
    jitter_cushion, last_stall, last_decay = 0, -math.huge, -math.huge
end)
mp.register_event("file-loaded", update_live)
mp.observe_property("demuxer-cache-duration", "number", on_cache)
mp.observe_property("paused-for-cache", "bool", on_cache_stall)
mp.observe_property("pause", "bool", function(_, paused)
    if paused == false then on_cache(nil, mp.get_property_number("demuxer-cache-duration")) end
end)
