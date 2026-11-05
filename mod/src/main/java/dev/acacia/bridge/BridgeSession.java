package dev.acacia.bridge;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;

/**
 * The single bridge run: a join (ends in the vanilla connect screen) or a bare sign-in that adds an account (ends
 * back at {@code parent}). Drives the status, device code and error screens.
 */
public final class BridgeSession implements BridgeEvents {
	private static volatile BridgeSession current;

	private final Minecraft client;
	private final Screen parent;
	private final String server;
	/** The signed-in account; null for an offline join. */
	private final String accountId;
	private final BridgeStatusScreen status;
	private BridgeProcess process;
	private boolean failed;

	private BridgeSession(Minecraft client, Screen parent, String server, String accountId, Component title) {
		this.client = client;
		this.parent = parent;
		this.server = server;
		this.accountId = accountId;
		this.status = new BridgeStatusScreen(parent, title);
	}

	/** Joins {@code server} as the saved account, or offline as {@code username} when {@code accountId} is null. */
	public static void join(Minecraft client, Screen parent, String server, String accountId, String username) {
		List<String> args = new ArrayList<>(List.of("--server", server, "--listen", "127.0.0.1:0"));
		args.addAll(accountId == null ? List.of("--offline", username) : tokenArgs("--account", accountId));
		start(new BridgeSession(client, parent, server, accountId, Component.literal(server)), args);
	}

	/** Signs a new account in; on success it is saved and {@code parent} shown again. */
	public static void signIn(Minecraft client, Screen parent) {
		String id = UUID.randomUUID().toString();
		Component title = Component.translatable(AcaciaBridgeClient.MOD_ID + ".screen.add_account");
		start(new BridgeSession(client, parent, null, id, title), tokenArgs("--sign-in", id));
	}

	private static List<String> tokenArgs(String flag, String accountId) {
		try {
			return List.of(flag, accountId, "--tokens", BridgeConfig.securedTokensDir().toString());
		} catch (IOException e) {
			throw new UncheckedIOException(e);
		}
	}

	/** Kills any running bridge, shows this one's status screen, then finds (or downloads) the binary and starts it. */
	private static void start(BridgeSession session, List<String> args) {
		stop();
		String token = BridgeLink.begin();
		current = session;
		session.client.gui.setScreen(session.status);
		BridgeConfig config = BridgeConfig.load();
		CompletableFuture.supplyAsync(() -> {
			try {
				return BridgeInstaller.resolve(config, () -> session.client.execute(session.status::showDownloading));
			} catch (IOException e) {
				throw new UncheckedIOException(e);
			}
		}).whenCompleteAsync((binary, error) -> {
			if (current != session) {
				return;
			}
			if (error != null) {
				Throwable cause = error.getCause() instanceof UncheckedIOException io ? io.getCause() : error;
				AcaciaBridgeClient.LOGGER.error("Could not get the bridge", cause);
				session.fail(Component.translatable(AcaciaBridgeClient.MOD_ID + ".error.install", cause.getMessage()));
				return;
			}
			try {
				session.process = BridgeProcess.start(binary, args, token, session, session.client);
			} catch (IOException e) {
				AcaciaBridgeClient.LOGGER.error("Could not start bridge at {}", binary, e);
				session.fail(Component.translatable(AcaciaBridgeClient.MOD_ID + ".error.spawn", binary.toString(), e.getMessage()));
			}
		}, session.client);
	}

	/** Kills the running bridge, if any. Safe from any thread and when nothing runs. */
	public static synchronized void stop() {
		BridgeLink.clear();
		BridgeSession session = current;
		current = null;
		if (session != null && session.process != null) {
			session.process.kill();
		}
	}

	static void cancel(BridgeStatusScreen screen) {
		if (current != null && current.status == screen) {
			stop();
		}
	}

	private boolean isSignInOnly() {
		return server == null;
	}

	@Override
	public void onListening(int port) {
		if (current != this || failed) {
			return;
		}
		BridgeLink.listening(port);
		ServerData data = new ServerData("Bedrock " + server, "127.0.0.1:" + port, ServerData.Type.OTHER);
		ConnectScreen.startConnecting(parent, client, new ServerAddress("127.0.0.1", port), data, false, null);
	}

	@Override
	public void onDeviceCode(String url, String code) {
		status.showDeviceCode(url, code);
	}

	@Override
	public void onSignedIn(String name) {
		BridgeConfig.load().putAccount(accountId, name);
		if (isSignInOnly() && current == this) {
			client.gui.setScreen(parent);
		} else {
			status.showConnecting(name);
		}
	}

	@Override
	public void onError(String message) {
		AcaciaBridgeClient.LOGGER.error("Bridge error: {}", message);
		// After "listening" the vanilla connection owns the screen; the bridge closes it and the reason shows there.
		if (client.gui.screen() == status) {
			fail(Component.literal(message));
		}
	}

	@Override
	public void onExit(int code, boolean ready) {
		boolean finished = isSignInOnly() ? code == 0 : ready;
		if (!finished && !failed) {
			fail(Component.translatable(AcaciaBridgeClient.MOD_ID + ".error.exited", code));
		}
		if (current == this) {
			current = null;
		}
	}

	private void fail(Component reason) {
		failed = true;
		stop();
		client.gui.setScreen(new DisconnectedScreen(parent, Component.translatable(AcaciaBridgeClient.MOD_ID + ".screen.error"), reason));
	}
}
