package dev.acacia.bridge.forms;

import java.nio.charset.StandardCharsets;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import dev.acacia.bridge.AcaciaBridgeClient;
import dev.acacia.bridge.BridgeLink;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.minecraft.client.Minecraft;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

/** The `acacia_bridge:form` plugin channel: the whole payload is one JSON object (docs/DESIGN.md, Forms). */
public record FormPayload(String json) implements CustomPacketPayload {
	public static final Type<FormPayload> TYPE = new Type<>(Identifier.fromNamespaceAndPath(AcaciaBridgeClient.MOD_ID, "form"));
	private static final StreamCodec<RegistryFriendlyByteBuf, FormPayload> CODEC = StreamCodec.of(
			(buf, p) -> buf.writeBytes(p.json.getBytes(StandardCharsets.UTF_8)),
			buf -> new FormPayload(buf.readCharSequence(buf.readableBytes(), StandardCharsets.UTF_8).toString()));

	public static void register() {
		PayloadTypeRegistry.clientboundPlay().register(TYPE, CODEC);
		PayloadTypeRegistry.serverboundPlay().register(TYPE, CODEC);
		ClientPlayNetworking.registerGlobalReceiver(TYPE, (payload, context) -> handle(context.client(), payload));
	}

	static void send(JsonObject reply) {
		if (BridgeLink.connected()) {
			ClientPlayNetworking.send(new FormPayload(reply.toString()));
		}
	}

	/** Forms come from the bridge only: any other server's payload on this channel is dropped. */
	private static void handle(Minecraft client, FormPayload payload) {
		if (!BridgeLink.connected()) {
			return;
		}
		JsonObject form = JsonParser.parseString(payload.json).getAsJsonObject();
		switch (form.get("op").getAsString()) {
			case "open" -> client.gui.setScreen(new FormScreen(form));
			case "close" -> {
				if (client.gui.screen() instanceof FormScreen screen) {
					screen.closedByServer();
				}
			}
			default -> AcaciaBridgeClient.LOGGER.warn("unknown form op in {}", payload.json);
		}
	}

	@Override
	public Type<? extends CustomPacketPayload> type() {
		return TYPE;
	}
}
