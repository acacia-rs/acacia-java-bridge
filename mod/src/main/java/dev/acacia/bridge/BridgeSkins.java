package dev.acacia.bridge;

import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.regex.Pattern;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.authlib.GameProfile;
import com.mojang.authlib.properties.Property;

/** What the bridge's loopback skin endpoint looks like to the client (see the skins mixins and docs/DESIGN.md, Skins). */
public final class BridgeSkins {
	private static final String PREFIX = "http://127.0.0.1:";
	private static final Pattern URL = Pattern.compile("^http://127\\.0\\.0\\.1:\\d{1,5}/acacia-skin/[0-9a-f]{16}\\.png$");

	private BridgeSkins() {}

	/** The URL of a skin on the bridge's own skin server: exact port, fixed path shape, nothing else. */
	public static boolean isBridgeUrl(String url) {
		int port = BridgeLink.skinPort();
		return port > 0 && url != null && url.startsWith(PREFIX + port + "/") && URL.matcher(url).matches();
	}

	/** Exactly one unsigned `textures` property, only while connected to the bridge, whose every texture is on the bridge endpoint. */
	public static boolean isBridgeProfile(GameProfile profile) {
		if (!BridgeLink.connected()) {
			return false;
		}
		var properties = profile.properties().get("textures");
		if (properties.size() != 1) {
			return false;
		}
		Property property = properties.iterator().next();
		if (property.hasSignature()) {
			return false;
		}
		try {
			JsonObject textures = JsonParser.parseString(new String(Base64.getDecoder().decode(property.value()), StandardCharsets.UTF_8))
				.getAsJsonObject().getAsJsonObject("textures");
			if (textures == null || textures.size() == 0) {
				return false;
			}
			for (var texture : textures.entrySet()) {
				if (!isBridgeUrl(texture.getValue().getAsJsonObject().get("url").getAsString())) {
					return false;
				}
			}
			return true;
		} catch (RuntimeException e) {
			return false;
		}
	}
}
