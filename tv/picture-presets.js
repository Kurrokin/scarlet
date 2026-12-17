'use strict';

// Launcher shortcuts retain LG's authoritative modes and HDR/Dolby dimensions.
module.exports = function normalizePresets(value) {
  if (!Array.isArray(value)) return undefined;
  const ids = new Set();
  return value.slice(0, 40).filter(item => item && typeof item.id === 'string' &&
    /^[a-zA-Z0-9_-]{1,64}$/.test(item.id) && !ids.has(item.id) && ids.add(item.id) &&
    typeof item.name === 'string' && item.name.trim() && typeof item.mode === 'string' &&
    /^[a-zA-Z0-9]{1,48}$/.test(item.mode)).map(item => ({ id: item.id, name: item.name.trim().slice(0, 48),
      mode: item.mode, ...(Number.isFinite(item.backlight) && { backlight: Math.max(0, Math.min(100, Math.round(item.backlight))) }) }));
};
