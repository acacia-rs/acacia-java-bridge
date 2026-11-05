package dev.acacia.bridge;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.time.Instant;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;

import net.fabricmc.loader.api.FabricLoader;

/**
 * Finds the bridge binary: a configured path, else this mod version's release asset, downloaded once into
 * {@code config/acacia_bridge/bin/<version>/}. The download must match the SHA-256 the release CI baked into this
 * jar ({@code bridge.sha256}); a checksum fetched beside the binary would not stop a swapped release.
 */
public final class BridgeInstaller {
	private static final String RELEASES = "https://github.com/acacia-rs/acacia-java-bridge/releases/download/v";
	private static final String HASHES = "/assets/" + AcaciaBridgeClient.MOD_ID + "/bridge.sha256";

	private static final long MAX_BYTES = 200L << 20;
	private static final Duration MAX_DOWNLOAD = Duration.ofMinutes(10);

	private BridgeInstaller() {}

	/** The binary to run, downloading it first when needed. Blocking: call it off the client thread. */
	public static Path resolve(BridgeConfig config, Runnable onDownload) throws IOException {
		Optional<Path> configured = config.configuredPath();
		if (configured.isPresent()) {
			return configured.get();
		}
		Map<String, String> hashes = bakedHashes();
		if (hashes.isEmpty()) {
			if (!FabricLoader.getInstance().isDevelopmentEnvironment()) {
				throw new IOException("This build carries no bridge checksum and is not a development run; refusing to run an unverified binary");
			}
			return config.devPath();
		}
		String asset = assetName();
		String expected = hashes.get(asset);
		if (expected == null) {
			throw new IOException("No bridge build for this platform (" + asset + ")");
		}
		String version = modVersion();
		Path target = BridgeConfig.dataDir().resolve("bin").resolve(version).resolve(asset);
		if (Files.isRegularFile(target) && expected.equals(sha256(target))) {
			return target;
		}
		onDownload.run();
		download(URI.create(RELEASES + version + "/" + asset), target, expected);
		return target;
	}

	private static void download(URI uri, Path target, String expected) throws IOException {
		Files.createDirectories(target.getParent());
		Path partial = target.resolveSibling(target.getFileName() + ".part");
		HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(15)).followRedirects(HttpClient.Redirect.NORMAL).build();
		AcaciaBridgeClient.LOGGER.info("Downloading bridge from {}", uri);
		try {
			HttpResponse<InputStream> response = http.send(HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(30)).build(), HttpResponse.BodyHandlers.ofInputStream());
			try (InputStream body = response.body()) {
				if (response.statusCode() != 200) {
					throw new IOException("Downloading " + uri + ": HTTP " + response.statusCode());
				}
				copyCapped(body, partial);
			}
		} catch (InterruptedException e) {
			Files.deleteIfExists(partial);
			Thread.currentThread().interrupt();
			throw new IOException("Download interrupted", e);
		} catch (IOException e) {
			Files.deleteIfExists(partial);
			throw e;
		}
		String actual = sha256(partial);
		if (!expected.equals(actual)) {
			Files.deleteIfExists(partial);
			throw new IOException("The downloaded bridge does not match this mod's SHA-256 (got " + actual + ")");
		}
		Files.move(partial, target, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
		if (!target.toFile().setExecutable(true)) {
			throw new IOException("Could not make " + target + " executable");
		}
	}

	/** Writes at most {@link #MAX_BYTES} and gives up after {@link #MAX_DOWNLOAD}: a stalled or endless response must not wedge the screen or fill the disk. */
	private static void copyCapped(InputStream in, Path file) throws IOException {
		Instant deadline = Instant.now().plus(MAX_DOWNLOAD);
		long total = 0;
		try (OutputStream out = Files.newOutputStream(file)) {
			byte[] buffer = new byte[1 << 16];
			for (int n; (n = in.read(buffer)) > 0; ) {
				total += n;
				if (total > MAX_BYTES || Instant.now().isAfter(deadline)) {
					throw new IOException("The bridge download is too large or too slow");
				}
				out.write(buffer, 0, n);
			}
		}
	}

	/** {@code bridge.sha256} lines: {@code <hex sha256>  <asset name>}, as sha256sum writes them. */
	private static Map<String, String> bakedHashes() throws IOException {
		Map<String, String> hashes = new HashMap<>();
		try (InputStream in = BridgeInstaller.class.getResourceAsStream(HASHES)) {
			if (in == null) {
				return hashes;
			}
			BufferedReader reader = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
			for (String line; (line = reader.readLine()) != null; ) {
				String[] parts = line.trim().split("\\s+\\*?", 2);
				if (parts.length == 2) {
					hashes.put(parts[1], parts[0].toLowerCase(Locale.ROOT));
				}
			}
		}
		return hashes;
	}

	/** The release asset for this machine; the names the release workflow uploads. */
	static String assetName() {
		String os = System.getProperty("os.name").toLowerCase(Locale.ROOT);
		String arch = System.getProperty("os.arch").toLowerCase(Locale.ROOT);
		String cpu = arch.equals("amd64") || arch.equals("x86_64") ? "x86_64" : arch.equals("aarch64") || arch.equals("arm64") ? "aarch64" : arch;
		if (os.contains("win")) {
			return "acacia-java-bridge-windows-" + cpu + ".exe";
		}
		return "acacia-java-bridge-" + (os.contains("mac") ? "macos" : "linux") + "-" + cpu;
	}

	private static String modVersion() {
		return FabricLoader.getInstance().getModContainer(AcaciaBridgeClient.MOD_ID).orElseThrow().getMetadata().getVersion().getFriendlyString();
	}

	private static String sha256(Path file) throws IOException {
		try {
			MessageDigest digest = MessageDigest.getInstance("SHA-256");
			try (InputStream in = Files.newInputStream(file)) {
				byte[] buffer = new byte[1 << 16];
				for (int n; (n = in.read(buffer)) > 0; ) {
					digest.update(buffer, 0, n);
				}
			}
			return HexFormat.of().formatHex(digest.digest());
		} catch (NoSuchAlgorithmException e) {
			throw new IllegalStateException("SHA-256 is always available", e);
		}
	}
}
