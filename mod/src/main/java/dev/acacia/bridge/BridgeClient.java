package dev.acacia.bridge;

import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;

/** Whether the running connection is to the bridge, which sends this brand in its configuration phase. */
public final class BridgeClient {
	/** Same string as {@code BRAND} in the bridge's {@code java/config.rs}. */
	private static final String BRAND = "acacia-bridge";

	private BridgeClient() {}

	public static boolean connectedToBridge() {
		ClientPacketListener connection = Minecraft.getInstance().getConnection();
		return connection != null && BRAND.equals(connection.serverBrand());
	}
}
