package dev.acacia.bridge;

import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;

import net.fabricmc.loader.api.FabricLoader;

/** Settings in {@code config/acacia_bridge.properties}; the system property {@code acacia.bridge.path} wins. */
public final class BridgeConfig {
	private static final String PATH_PROPERTY = "acacia.bridge.path";
	private static final String DEFAULT_ADDRESS = "127.0.0.1:19132";
	private static final String DEFAULT_USERNAME = "Player";

	private final Path file;
	private final Properties props = new Properties();

	private BridgeConfig(Path file) {
		this.file = file;
	}

	public static BridgeConfig load() {
		BridgeConfig config = new BridgeConfig(FabricLoader.getInstance().getConfigDir().resolve("acacia_bridge.properties"));
		if (Files.isRegularFile(config.file)) {
			try (Reader reader = Files.newBufferedReader(config.file)) {
				config.props.load(reader);
			} catch (IOException e) {
				AcaciaBridgeClient.LOGGER.warn("Could not read {}", config.file, e);
			}
		}
		return config;
	}

	public Path bridgePath() {
		String override = System.getProperty(PATH_PROPERTY);
		if (override == null || override.isBlank()) {
			override = props.getProperty("bridge.path");
		}
		if (override != null && !override.isBlank()) {
			return Path.of(override);
		}
		// Dev default: the game runs in mod/run, the Rust workspace target dir is at the repo root.
		return FabricLoader.getInstance().getGameDir().resolve("../../target/debug/acacia-java-bridge").normalize();
	}

	public String address() {
		return props.getProperty("last.address", DEFAULT_ADDRESS);
	}

	public String username() {
		return props.getProperty("last.username", DEFAULT_USERNAME);
	}

	public void saveLastJoin(String address, String username) {
		props.setProperty("last.address", address);
		props.setProperty("last.username", username);
		try {
			Files.createDirectories(file.getParent());
			try (Writer writer = Files.newBufferedWriter(file)) {
				props.store(writer, "acacia bridge");
			}
		} catch (IOException e) {
			AcaciaBridgeClient.LOGGER.warn("Could not write {}", file, e);
		}
	}
}
