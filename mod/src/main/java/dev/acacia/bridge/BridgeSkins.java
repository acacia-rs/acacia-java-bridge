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
	private static final Pattern URL = Pattern.compile("^http://127\\.0\\.0\\.1:\\d{1,5}/acacia-skin/[0-9a-f]{16}\\.png$");

	private BridgeSkins() {}

	public static boolean isBridgeUrl(String url) {
		return url != null && URL.matcher(url).matches();
	}

	/** An unsigned `textures` property whose every texture is on the bridge endpoint. */
	public static boolean isBridgeProfile(GameProfile profile) {
		for (Property property : profile.properties().get("textures")) {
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
		return false;
	}
}
