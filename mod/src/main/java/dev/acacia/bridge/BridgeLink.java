package dev.acacia.bridge;

import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.util.HexFormat;
import java.util.concurrent.CompletableFuture;

import io.netty.buffer.Unpooled;
import net.fabricmc.fabric.api.client.networking.v1.ClientLoginNetworking;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.resources.Identifier;

/**
 * Whether the current connection is to our own bridge (docs/DESIGN.md, Security). The bridge's login query
 * `acacia_bridge:auth` is answered with the run's token only while a bridge session is listening (or, for a bridge started by
 * hand in a development environment, when {@link #TOKEN_ENV} is set); that answer is what turns the bridge-only features on (forms, bridge skins). Every
 * disconnect clears it, so ordinary servers never see them.
 */
public final class BridgeLink {
	/** Also read by the bridge; never passed on the command line. */
	public static final String TOKEN_ENV = "ACACIA_BRIDGE_TOKEN";
	private static final Identifier AUTH = Identifier.fromNamespaceAndPath(AcaciaBridgeClient.MOD_ID, "auth");

	private static volatile String sessionToken;
	private static volatile int sessionPort;
	private static volatile int skinPort;

	private BridgeLink() {}

	public static void register() {
		ClientLoginNetworking.registerGlobalReceiver(AUTH, (client, handler, query, callbacks) -> {
			String token = sessionToken != null ? (sessionPort > 0 ? sessionToken : null) : handStartedToken();
			int port = parsePort(query);
			if (token == null || token.isEmpty() || port <= 0) {
				return CompletableFuture.completedFuture(null);
			}
			skinPort = port;
			FriendlyByteBuf answer = new FriendlyByteBuf(Unpooled.buffer());
			answer.writeBytes(token.getBytes(StandardCharsets.UTF_8));
			return CompletableFuture.completedFuture(answer);
		});
	}

	/** The env token only counts in a Fabric development environment (qa harnesses), never in an installed client. */
	private static String handStartedToken() {
		return FabricLoader.getInstance().isDevelopmentEnvironment() ? System.getenv(TOKEN_ENV) : null;
	}

	/** A fresh 128-bit token for the bridge about to start. */
	static String begin() {
		byte[] bytes = new byte[16];
		new SecureRandom().nextBytes(bytes);
		clear();
		sessionToken = HexFormat.of().formatHex(bytes);
		return sessionToken;
	}

	static void listening(int port) {
		sessionPort = port;
	}

	static void clear() {
		sessionToken = null;
		sessionPort = 0;
		skinPort = 0;
	}

	/** True once the bridge has authenticated this connection. */
	public static boolean connected() {
		return skinPort > 0;
	}

	/** The bridge's skin server port; 0 when not connected to a bridge. */
	public static int skinPort() {
		return skinPort;
	}

	private static int parsePort(FriendlyByteBuf query) {
		try {
			int port = Integer.parseInt(query.toString(query.readerIndex(), Math.min(query.readableBytes(), 8), StandardCharsets.US_ASCII));
			return port > 0 && port <= 65535 ? port : 0;
		} catch (NumberFormatException e) {
			return 0;
		}
	}
}
