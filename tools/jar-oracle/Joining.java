import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.UUID;
import net.minecraft.network.ProtocolInfo;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.custom.BrandPayload;
import net.minecraft.network.protocol.configuration.ClientboundFinishConfigurationPacket;
import net.minecraft.network.protocol.configuration.ClientboundSelectKnownPacks;
import net.minecraft.network.protocol.configuration.ConfigurationProtocols;
import net.minecraft.network.protocol.configuration.ServerboundFinishConfigurationPacket;
import net.minecraft.network.protocol.configuration.ServerboundSelectKnownPacks;
import net.minecraft.network.protocol.handshake.ClientIntent;
import net.minecraft.network.protocol.handshake.ClientIntentionPacket;
import net.minecraft.network.protocol.handshake.HandshakeProtocols;
import net.minecraft.network.protocol.login.ClientboundLoginCompressionPacket;
import net.minecraft.network.protocol.login.ClientboundLoginDisconnectPacket;
import net.minecraft.network.protocol.login.LoginProtocols;
import net.minecraft.network.protocol.login.ServerboundCustomQueryAnswerPacket;
import net.minecraft.network.protocol.login.ServerboundHelloPacket;
import net.minecraft.network.protocol.login.ServerboundLoginAcknowledgedPacket;
import net.minecraft.network.protocol.ping.ClientboundPongResponsePacket;
import net.minecraft.network.protocol.ping.ServerboundPingRequestPacket;
import net.minecraft.network.protocol.status.ServerboundStatusRequestPacket;
import net.minecraft.network.protocol.status.StatusProtocols;
import net.minecraft.server.packs.repository.KnownPack;

/**
 * The handshake, status, login and configuration packets the bridge reads ("sb_" labels) and the ones it writes
 * that the jar can build ("cb_"), with known values. Output is `java/jar_values/joining.txt`.
 */
public class Joining {
    static void emit(ProtocolInfo<?> info, String label, Packet<?> packet) {
        Jar.emit(info, label, packet);
    }

    public static void main(String[] args) {
        Jar.start();
        var handshake = HandshakeProtocols.SERVERBOUND;
        for (ClientIntent intent : ClientIntent.values()) {
            emit(handshake, "sb_intention_" + intent.name().toLowerCase(), new ClientIntentionPacket(777, "127.0.0.1", 54321, intent));
        }
        emit(StatusProtocols.SERVERBOUND, "sb_status_request", ServerboundStatusRequestPacket.INSTANCE);
        emit(StatusProtocols.SERVERBOUND, "sb_ping_request", new ServerboundPingRequestPacket(0x8102030405060708L));
        emit(StatusProtocols.CLIENTBOUND, "cb_pong_response", new ClientboundPongResponsePacket(0x8102030405060708L));

        var login = LoginProtocols.SERVERBOUND;
        var uuid = new UUID(0x0123456789abcdefL, 0x8011223344556677L);
        emit(login, "sb_hello", new ServerboundHelloPacket("Steve_123", uuid));
        byte[] token = "0123456789abcdef".getBytes(StandardCharsets.UTF_8);
        emit(login, "sb_custom_query_answer", new ServerboundCustomQueryAnswerPacket(1, buf -> buf.writeBytes(token)));
        emit(login, "sb_custom_query_unanswered", new ServerboundCustomQueryAnswerPacket(1, null));
        emit(login, "sb_login_acknowledged", ServerboundLoginAcknowledgedPacket.INSTANCE);
        emit(LoginProtocols.CLIENTBOUND, "cb_login_compression", new ClientboundLoginCompressionPacket(256));
        emit(LoginProtocols.CLIENTBOUND, "cb_login_disconnect", new ClientboundLoginDisconnectPacket(
            Component.literal("The Bedrock bridge needs Java 26.3 (protocol 777).")));

        var core = new KnownPack("minecraft", "core", "26.3");
        var config = ConfigurationProtocols.SERVERBOUND;
        emit(config, "sb_select_known_packs", new ServerboundSelectKnownPacks(List.of(core)));
        emit(config, "sb_finish_configuration", ServerboundFinishConfigurationPacket.INSTANCE);
        var out = ConfigurationProtocols.CLIENTBOUND;
        emit(out, "cb_select_known_packs", new ClientboundSelectKnownPacks(List.of(core)));
        emit(out, "cb_brand", new ClientboundCustomPayloadPacket(new BrandPayload("acacia-bridge")));
        emit(out, "cb_finish_configuration", ClientboundFinishConfigurationPacket.INSTANCE);
    }
}
