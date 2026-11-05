package dev.acacia.bridge;

import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Optional;
import java.util.Properties;

import net.fabricmc.loader.api.FabricLoader;

/**
 * Settings in {@code config/acacia_bridge.properties}; the system property {@code acacia.bridge.path} wins.
 * Saved accounts are ids (also their token file names under {@link #tokensDir()}) with the gamertag last seen.
 */
public final class BridgeConfig {
	private static final String PATH_PROPERTY = "acacia.bridge.path";
	private static final String DEFAULT_ADDRESS = "127.0.0.1:19132";
	private static final String DEFAULT_USERNAME = "Player";

	public record SavedAccount(String id, String name) {}

	private final Path file;
	private final Properties props = new Properties();

	private BridgeConfig(Path file) {
		this.file = file;
	}

	public static BridgeConfig load() {
		BridgeConfig config = new BridgeConfig(configDir().resolve("acacia_bridge.properties"));
		if (Files.isRegularFile(config.file)) {
			try (Reader reader = Files.newBufferedReader(config.file)) {
				config.props.load(reader);
			} catch (IOException e) {
				AcaciaBridgeClient.LOGGER.warn("Could not read {}", config.file, e);
			}
		}
		return config;
	}

	/** A bridge binary chosen by the user, if any (see {@link BridgeInstaller} otherwise). */
	public Optional<Path> configuredPath() {
		String override = System.getProperty(PATH_PROPERTY);
		if (override == null || override.isBlank()) {
			override = props.getProperty("bridge.path");
		}
		return override == null || override.isBlank() ? Optional.empty() : Optional.of(Path.of(override));
	}

	/** The game runs in mod/run, the Rust workspace target dir is at the repo root. */
	public Path devPath() {
		return FabricLoader.getInstance().getGameDir().resolve("../../target/debug/acacia-java-bridge").normalize();
	}

	/** Downloaded binaries and tokens. */
	public static Path dataDir() {
		return configDir().resolve("acacia_bridge");
	}

	/** Refresh tokens: one file per account, written by the bridge. */
	public static Path tokensDir() {
		return dataDir().resolve("tokens");
	}

	/** {@link #tokensDir()} made owner-only (`rwx------`), an existing one tightened: that protects the files the bridge writes inside. */
	public static Path securedTokensDir() throws IOException {
		Path dir = tokensDir();
		Files.createDirectories(dir.getParent());
		try {
			if (!Files.isDirectory(dir)) {
				Files.createDirectory(dir, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")));
			}
			Files.setPosixFilePermissions(dir, PosixFilePermissions.fromString("rwx------"));
		} catch (UnsupportedOperationException e) {
			Files.createDirectories(dir);
		}
		return dir;
	}

	public String address() {
		return props.getProperty("last.address", DEFAULT_ADDRESS);
	}

	public String username() {
		return props.getProperty("last.username", DEFAULT_USERNAME);
	}

	/** The account last joined with; empty for offline. */
	public String lastAccount() {
		return props.getProperty("last.account", "");
	}

	public void saveLastJoin(String address, String username, String accountId) {
		props.setProperty("last.address", address);
		props.setProperty("last.username", username);
		props.setProperty("last.account", accountId);
		save();
	}

	public List<SavedAccount> accounts() {
		List<SavedAccount> accounts = new ArrayList<>();
		for (String id : accountIds()) {
			accounts.add(new SavedAccount(id, props.getProperty("account." + id + ".name", id)));
		}
		return accounts;
	}

	/** Adds the account, or renames it when it is already saved (gamertags change). */
	public void putAccount(String id, String name) {
		List<String> ids = accountIds();
		if (!ids.contains(id)) {
			ids.add(id);
			props.setProperty("accounts", String.join(",", ids));
		}
		props.setProperty("account." + id + ".name", name);
		save();
	}

	/** Forgets the account and deletes its tokens. */
	public void removeAccount(String id) {
		List<String> ids = accountIds();
		ids.remove(id);
		props.setProperty("accounts", String.join(",", ids));
		props.remove("account." + id + ".name");
		save();
		try {
			Files.deleteIfExists(tokensDir().resolve(id + ".json"));
		} catch (IOException e) {
			AcaciaBridgeClient.LOGGER.warn("Could not delete the tokens of account {}", id, e);
		}
	}

	private List<String> accountIds() {
		String ids = props.getProperty("accounts", "");
		return new ArrayList<>(ids.isBlank() ? List.of() : Arrays.asList(ids.split(",")));
	}

	private void save() {
		try {
			Files.createDirectories(file.getParent());
			try (Writer writer = Files.newBufferedWriter(file)) {
				props.store(writer, "acacia bridge");
			}
		} catch (IOException e) {
			AcaciaBridgeClient.LOGGER.warn("Could not write {}", file, e);
		}
	}

	private static Path configDir() {
		return FabricLoader.getInstance().getConfigDir();
	}
}
