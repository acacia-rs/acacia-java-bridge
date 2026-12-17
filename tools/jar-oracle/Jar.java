import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.lang.reflect.Field;
import java.util.HexFormat;
import net.minecraft.core.RegistryAccess;
import net.minecraft.network.ProtocolInfo;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.game.GameProtocols;

/** Shared by the sample generators: booted registries, the play protocols, packet encoding and field pokes. */
final class Jar {
    // Bootstrap swaps System.out for a logger
    static final java.io.PrintStream OUT = System.out;
    static RegistryAccess.Frozen access;
    static ProtocolInfo<?> playClientbound;
    static ProtocolInfo<?> playServerbound;

    static void start() {
        try {
            access = Boot.start();
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
        GameProtocols.Context context = new GameProtocols.Context() {
            public boolean hasInfiniteMaterials() { return true; }
            public boolean canUseCommandBlocks() { return true; }
        };
        playClientbound = GameProtocols.CLIENTBOUND_TEMPLATE.bind(RegistryFriendlyByteBuf.decorator(access));
        playServerbound = GameProtocols.SERVERBOUND_TEMPLATE.bind(RegistryFriendlyByteBuf.decorator(access), context);
    }

    /** The whole frame (id, body) the jar writes for `packet`. */
    @SuppressWarnings({"unchecked", "rawtypes"})
    static String hex(ProtocolInfo info, Packet<?> packet) {
        ByteBuf out = Unpooled.buffer();
        info.codec().encode(out, (Packet) packet);
        byte[] bytes = new byte[out.readableBytes()];
        out.readBytes(bytes);
        return HexFormat.of().formatHex(bytes);
    }

    static void emit(ProtocolInfo<?> info, String label, Packet<?> packet) {
        OUT.println(label + " " + hex(info, packet));
    }

    /** An instance without running a constructor, for packets only buildable from live game objects. */
    static <T> T blank(Class<T> type) {
        try {
            Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
            f.setAccessible(true);
            return type.cast(((sun.misc.Unsafe) f.get(null)).allocateInstance(type));
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    static void set(Object target, String name, Object value) {
        try {
            Field f = target.getClass().getDeclaredField(name);
            f.setAccessible(true);
            f.set(target, value);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    /** A private static, such as an entity data accessor. */
    @SuppressWarnings("unchecked")
    static <T> T constant(Class<?> type, String name) {
        try {
            Field f = type.getDeclaredField(name);
            f.setAccessible(true);
            return (T) f.get(null);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }
}
