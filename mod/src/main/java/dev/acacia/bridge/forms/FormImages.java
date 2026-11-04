package dev.acacia.bridge.forms;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;
import javax.imageio.ImageIO;

import com.mojang.blaze3d.platform.NativeImage;
import dev.acacia.bridge.AcaciaBridgeClient;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.Resource;

/**
 * Button images of a Bedrock form: `data` is a URL (fetched off-thread, cached) or a Bedrock texture path such as
 * `textures/items/apple`, mapped to the Java resource of the same name. {@link #get} never blocks; null until ready or if
 * the image could not be had.
 */
final class FormImages {
	record Image(Identifier id, int width, int height) {
	}

	private static final int MAX_BYTES = 2 << 20;
	private static final Map<String, CompletableFuture<Image>> CACHE = new ConcurrentHashMap<>();
	private static final AtomicInteger COUNTER = new AtomicInteger();
	private static final HttpClient HTTP = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(5))
			.followRedirects(HttpClient.Redirect.NORMAL).build();

	private FormImages() {
	}

	static Image get(String data) {
		return CACHE.computeIfAbsent(data, FormImages::load).getNow(null);
	}

	private static CompletableFuture<Image> load(String data) {
		if (data.startsWith("http://") || data.startsWith("https://")) {
			return fetch(data);
		}
		return CompletableFuture.completedFuture(fromResource(data));
	}

	private static Image fromResource(String path) {
		String name = path.replaceFirst("\\.png$", "").replace("textures/items/", "textures/item/").replace("textures/blocks/", "textures/block/");
		Optional<Resource> resource = Minecraft.getInstance().getResourceManager().getResource(Identifier.withDefaultNamespace(name + ".png"));
		if (resource.isEmpty()) {
			return null;
		}
		try (InputStream in = resource.get().open()) {
			return register(NativeImage.read(in));
		} catch (IOException e) {
			AcaciaBridgeClient.LOGGER.warn("form image {}: {}", path, e.toString());
			return null;
		}
	}

	private static CompletableFuture<Image> fetch(String url) {
		CompletableFuture<Image> result = new CompletableFuture<>();
		try {
			HttpRequest request = HttpRequest.newBuilder(URI.create(url)).timeout(Duration.ofSeconds(8)).build();
			HTTP.sendAsync(request, HttpResponse.BodyHandlers.ofByteArray()).thenAccept(response -> {
				try {
					byte[] body = response.body();
					if (response.statusCode() != 200 || body.length > MAX_BYTES) {
						throw new IOException("status " + response.statusCode() + ", " + body.length + " bytes");
					}
					NativeImage image = NativeImage.read(toPng(body));
					Minecraft.getInstance().execute(() -> result.complete(register(image)));
				} catch (IOException | RuntimeException e) {
					fail(url, e, result);
				}
			}).exceptionally(e -> {
				fail(url, e, result);
				return null;
			});
		} catch (RuntimeException e) {
			fail(url, e, result);
		}
		return result;
	}

	private static void fail(String url, Throwable e, CompletableFuture<Image> result) {
		AcaciaBridgeClient.LOGGER.warn("form image {}: {}", url, e.toString());
		result.complete(null);
	}

	/** NativeImage reads PNG only; Bedrock servers also point at JPEG and GIF. */
	private static byte[] toPng(byte[] body) throws IOException {
		if (body.length > 4 && body[1] == 'P' && body[2] == 'N' && body[3] == 'G') {
			return body;
		}
		var decoded = ImageIO.read(new ByteArrayInputStream(body));
		if (decoded == null) {
			throw new IOException("unreadable image");
		}
		ByteArrayOutputStream out = new ByteArrayOutputStream();
		ImageIO.write(decoded, "png", out);
		return out.toByteArray();
	}

	private static Image register(NativeImage image) {
		Identifier id = Identifier.fromNamespaceAndPath(AcaciaBridgeClient.MOD_ID, "form_image/" + COUNTER.incrementAndGet());
		Minecraft.getInstance().getTextureManager().register(id, new DynamicTexture(() -> id.toString(), image));
		return new Image(id, image.getWidth(), image.getHeight());
	}
}
