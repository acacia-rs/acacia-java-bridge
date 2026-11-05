package dev.acacia.bridge;

import dev.acacia.bridge.forms.FormPayload;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientLoginConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.network.chat.Component;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class AcaciaBridgeClient implements ClientModInitializer {
	public static final String MOD_ID = "acacia_bridge";
	public static final Logger LOGGER = LoggerFactory.getLogger(MOD_ID);

	@Override
	public void onInitializeClient() {
		BridgeLink.register();
		FormPayload.register();
		ScreenEvents.AFTER_INIT.register((client, screen, width, height) -> {
			if (screen instanceof JoinMultiplayerScreen) {
				Screens.getWidgets(screen).add(Button.builder(Component.translatable(MOD_ID + ".button.bedrock"),
								button -> client.gui.setScreen(new BedrockJoinScreen(screen)))
						.bounds(width - 86, 6, 80, 20)
						.build());
			} else if (screen instanceof DisconnectedScreen) {
				// A failed TCP connect to the bridge fires no connection event, only this screen.
				BridgeSession.stop();
			}
		});

		ClientLoginConnectionEvents.DISCONNECT.register((handler, client) -> BridgeSession.stop());
		ClientConfigurationConnectionEvents.DISCONNECT.register((handler, client) -> BridgeSession.stop());
		ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> BridgeSession.stop());
		ClientLifecycleEvents.CLIENT_STOPPING.register(client -> BridgeSession.stop());
		Runtime.getRuntime().addShutdownHook(new Thread(BridgeSession::stop, "acacia-bridge-shutdown"));
	}
}
