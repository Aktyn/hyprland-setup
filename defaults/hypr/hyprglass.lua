if hl.plugin.hyprglass then
	local hg = hl.plugin.hyprglass

	hg.config({
		enabled = true,
		default_theme = "dark",
		default_preset = "default",
		tint_color = 0xffffff00,

		brightness = 0.9,
		dark = { brightness = 0.82 },
		light = { adaptive_boost = 0.5 },

		layers = { enabled = 1 },
	})

  --TODO: adjust to gpui shell
	hg.layer("quickshell:bezel", { preset = "ui", mask_threshold = 0.3 })

	hl.window_rule({ match = { class = "mpv" }, tag = "+hyprglass_disabled" })
	hl.window_rule({ match = { class = "brave-*" }, tag = "+hyprglass_disabled" })

	-- Presets
	hg.preset("default", {
		glass_opacity = 1.0,
		blur_strength = 1.5,
		blur_iterations = 3,
		fresnel_strength = 0.75,
		specular_strength = 1.5,
		refraction_strength = 1.5,
		chromatic_aberration = 1.0,
		edge_thickness = 0.2,
		lens_distortion = 1.0,
		saturation = 1.0,
		brightness = 1.0,
		contrast = 0.95,
		vibrancy = 0.5,
		adaptive_dim = 0.0,
		adaptive_boost = 0.0,
	})

	hg.preset("clear", {
		glass_opacity = 0.8,
		blur_strength = 1.5,
		dark = { brightness = 0.7 },
		light = { brightness = 1.2 },
	})

	hg.preset("contrasted", {
		inherits = "high_contrast",
		contrast = 1.2,
		adaptive_dim = 1.5,
		dark = { tint_color = 0x02142aa9 },
	})
end
