package dev.acacia.bridge.forms;

import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.atomic.AtomicInteger;

import com.mojang.blaze3d.platform.NativeImage;
import dev.acacia.bridge.AcaciaBridgeClient;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.Resource;

/**
 * Button images of a Bedrock form: a Bedrock texture path such as `textures/items/apple`, mapped to the Java resource of the
 * same name. Remote URLs are not fetched (docs/DESIGN.md, Security). Textures live until the form screen goes ({@link #release}).
 * Client thread only.
 */
final class FormImages {
	record Image(Identifier id, int width, int height) {
	}

	private static final Image MISSING = new Image(null, 0, 0);
	private static final Map<String, Image> CACHE = new HashMap<>();
	private static final AtomicInteger COUNTER = new AtomicInteger();

	private FormImages() {
	}

	/** Null when the resource does not exist or is unreadable. */
	static Image get(String path) {
		Image image = CACHE.computeIfAbsent(path, FormImages::fromResource);
		return image == MISSING ? null : image;
	}

	/** Frees every texture made for the form screen that is closing. */
	static void release() {
		CACHE.values().stream().filter(image -> image != MISSING).forEach(image -> Minecraft.getInstance().getTextureManager().release(image.id));
		CACHE.clear();
	}

	private static Image fromResource(String path) {
		String name = path.replaceFirst("\\.png$", "").replace("textures/items/", "textures/item/").replace("textures/blocks/", "textures/block/");
		try {
			Optional<Resource> resource = Minecraft.getInstance().getResourceManager().getResource(Identifier.withDefaultNamespace(name + ".png"));
			if (resource.isEmpty()) {
				return MISSING;
			}
			try (InputStream in = resource.get().open()) {
				return register(NativeImage.read(in));
			}
		} catch (IOException | RuntimeException e) {
			AcaciaBridgeClient.LOGGER.warn("form image {}: {}", path, e.toString());
			return MISSING;
		}
	}

	private static Image register(NativeImage image) {
		Identifier id = Identifier.fromNamespaceAndPath(AcaciaBridgeClient.MOD_ID, "form_image/" + COUNTER.incrementAndGet());
		Minecraft.getInstance().getTextureManager().register(id, new DynamicTexture(() -> id.toString(), image));
		return new Image(id, image.getWidth(), image.getHeight());
	}
}
