import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.HexFormat;
import net.minecraft.SharedConstants;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.ProtocolInfo;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.game.GameProtocols;
import net.minecraft.server.Bootstrap;

/**
 * The 26.3 client's own play codecs as an oracle. Reads "<clientbound|serverbound> <label> <hex>" lines (hex is the
 * whole frame: packet id VarInt, then the body), decodes each with the jar's GameProtocols, and prints
 * "OK <label>", "TRAILING <label> <n> bytes", "REENCODE <label> <hex the jar writes>" or "ERR <label> <message>".
 */
public class FrameOracle {
    // Bootstrap swaps System.out for a logger
    static final java.io.PrintStream OUT = System.out;

    public static void main(String[] args) throws Exception {
        java.io.PrintStream err = System.err;
        RegistryAccess access;
        try {
            access = Boot.start();
        } catch (Throwable e) {
            e.printStackTrace(err);
            return;
        }
        GameProtocols.Context context = new GameProtocols.Context() {
            public boolean hasInfiniteMaterials() { return true; }
            public boolean canUseCommandBlocks() { return true; }
        };
        ProtocolInfo<?> clientbound = GameProtocols.CLIENTBOUND_TEMPLATE.bind(RegistryFriendlyByteBuf.decorator(access));
        ProtocolInfo<?> serverbound = GameProtocols.SERVERBOUND_TEMPLATE.bind(RegistryFriendlyByteBuf.decorator(access), context);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line = in.readLine(); line != null; line = in.readLine()) {
            String[] part = line.trim().split("\\s+");
            if (part.length < 3) continue;
            roundTrip(part[0].equals("clientbound") ? clientbound : serverbound, part[1], part[2]);
        }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    static void roundTrip(ProtocolInfo info, String label, String hex) {
        byte[] frame = HexFormat.of().parseHex(hex);
        try {
            ByteBuf buf = Unpooled.wrappedBuffer(frame);
            Object packet = info.codec().decode(buf);
            if (buf.readableBytes() > 0) {
                OUT.println("TRAILING " + label + " " + buf.readableBytes() + " bytes");
                return;
            }
            ByteBuf out = Unpooled.buffer();
            info.codec().encode(out, (Packet) packet);
            byte[] back = new byte[out.readableBytes()];
            out.readBytes(back);
            OUT.println(java.util.Arrays.equals(back, frame) ? "OK " + label : "REENCODE " + label + " in " + hex + " out " + HexFormat.of().formatHex(back));
        } catch (Throwable e) {
            Throwable root = e;
            while (root.getCause() != null) root = root.getCause();
            OUT.println("ERR " + label + " " + e.getMessage() + " <- " + root);
        }
    }
}
