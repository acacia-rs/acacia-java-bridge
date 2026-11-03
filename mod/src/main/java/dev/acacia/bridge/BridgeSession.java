package dev.acacia.bridge;

import java.io.IOException;
import java.nio.file.Path;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;

/** The single bridge run for the current join attempt; drives the status, error and connect screens. */
public final class BridgeSession implements BridgeEvents {
	private static volatile BridgeSession current;

	private final Minecraft client;
	private final Screen parent;
	private final String server;
	private final BridgeStatusScreen status;
	private BridgeProcess process;
	private boolean failed;

	private BridgeSession(Minecraft client, Screen parent, String server) {
		this.client = client;
		this.parent = parent;
		this.server = server;
		this.status = new BridgeStatusScreen(parent, server);
	}

	/** Kills any running bridge, starts a new one and shows its status screen. */
	public static void start(Minecraft client, Screen parent, String server, String username) {
		stop();
		BridgeSession session = new BridgeSession(client, parent, server);
		current = session;
		client.gui.setScreen(session.status);
		Path binary = BridgeConfig.load().bridgePath();
		try {
			session.process = BridgeProcess.start(binary, username, server, session, client);
		} catch (IOException e) {
			AcaciaBridgeClient.LOGGER.error("Could not start bridge at {}", binary, e);
			session.fail(Component.translatable(AcaciaBridgeClient.MOD_ID + ".error.spawn", binary.toString(), e.getMessage()));
		}
	}

	/** Kills the running bridge, if any. Safe from any thread and when nothing runs. */
	public static synchronized void stop() {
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

	@Override
	public void onListening(int port) {
		if (current != this || failed) {
			return;
		}
		ServerData data = new ServerData("Bedrock " + server, "127.0.0.1:" + port, ServerData.Type.OTHER);
		ConnectScreen.startConnecting(parent, client, new ServerAddress("127.0.0.1", port), data, false, null);
	}

	@Override
	public void onDeviceCode(String url, String code) {
		status.showDeviceCode(url, code);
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
		if (!ready && !failed) {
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
