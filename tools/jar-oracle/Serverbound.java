import java.security.PublicKey;
import java.time.Instant;
import java.util.BitSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import it.unimi.dsi.fastutil.ints.Int2ObjectLinkedOpenHashMap;
import net.minecraft.commands.arguments.ArgumentSignatures;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.PositionAndRotation;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.HashedPatchMap;
import net.minecraft.network.HashedStack;
import net.minecraft.network.chat.LastSeenMessages;
import net.minecraft.network.chat.MessageSignature;
import net.minecraft.network.chat.RemoteChatSession;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.custom.BrandPayload;
import net.minecraft.network.protocol.game.*;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.player.Abilities;
import net.minecraft.world.entity.player.Input;
import net.minecraft.world.entity.player.ProfilePublicKey;
import net.minecraft.world.inventory.ContainerInput;
import net.minecraft.world.item.Items;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/**
 * Every serverbound play packet the bridge reads, encoded by the jar with known values: "<label> <hex>" lines.
 * `java/jar_values/serverbound.txt` in the bridge is this output; its tests assert the same values.
 */
public class Serverbound {
    static void emit(String label, net.minecraft.network.protocol.Packet<?> packet) {
        Jar.emit(Jar.playServerbound, label, packet);
    }

    /** A registry number the tests need, as a "frame" of one hex number. */
    static <T> void id(String label, net.minecraft.core.Registry<T> registry, T value) {
        Jar.OUT.println(label + " " + String.format("%04x", registry.getId(value)));
    }

    public static void main(String[] args) {
        Jar.start();
        id("id_item_diamond", BuiltInRegistries.ITEM, Items.DIAMOND);
        id("id_item_diamond_sword", BuiltInRegistries.ITEM, Items.DIAMOND_SWORD);
        id("id_component_damage", BuiltInRegistries.DATA_COMPONENT_TYPE, DataComponents.DAMAGE);
        id("id_component_lore", BuiltInRegistries.DATA_COMPONENT_TYPE, DataComponents.LORE);
        id("id_effect_speed", BuiltInRegistries.MOB_EFFECT, MobEffects.SPEED.value());
        id("id_effect_haste", BuiltInRegistries.MOB_EFFECT, MobEffects.HASTE.value());
        id("id_effect_regeneration", BuiltInRegistries.MOB_EFFECT, MobEffects.REGENERATION.value());
        entities();
        chat();
        containers();
        movement();
        actions();
    }

    static void entities() {
        emit("interact_off", new ServerboundInteractPacket(300, InteractionHand.OFF_HAND, new Vec3(0.25, -0.5, 0.75), true));
        emit("interact_main", new ServerboundInteractPacket(1, InteractionHand.MAIN_HAND, new Vec3(-1.5, 2.0, 0.0), false));
        emit("attack", new ServerboundAttackPacket(70000));
        emit("punch", new ServerboundPunchPacket());
        emit("use_item_main", new ServerboundUseItemPacket(InteractionHand.MAIN_HAND, 300, 90.5f, -12.25f));
        emit("use_item_off", new ServerboundUseItemPacket(InteractionHand.OFF_HAND, 0, -179.5f, 89.0f));
        emit("set_carried_item", new ServerboundSetCarriedItemPacket(8));
        emit("pick_item_from_entity", new ServerboundPickItemFromEntityPacket(12, true));
    }

    static MessageSignature signature(int fill) {
        byte[] bytes = new byte[256];
        java.util.Arrays.fill(bytes, (byte) fill);
        return new MessageSignature(bytes);
    }

    static void chat() {
        BitSet seen = new BitSet();
        seen.set(0);
        seen.set(9);
        seen.set(19);
        var update = new LastSeenMessages.Update(300, seen, (byte) 0xd5);
        var at = Instant.ofEpochMilli(1_700_000_000_123L);
        emit("chat_signed", new ServerboundChatPacket("héllo 😀", at, -2L, Optional.of(signature(7)), update));
        emit("chat_unsigned", new ServerboundChatPacket("plain", at, 5L, Optional.empty(), update));
        emit("chat_command", new ServerboundChatCommandPacket("time set day"));
        var arguments = new ArgumentSignatures(List.of(new ArgumentSignatures.Entry("message", signature(0xab))));
        emit("chat_command_signed", new ServerboundChatCommandSignedPacket("msg Steve hello", at, 0xdeadbeefL, arguments, update));
        PublicKey key = new PublicKey() {
            public String getAlgorithm() { return "RSA"; }
            public String getFormat() { return "X.509"; }
            public byte[] getEncoded() { return new byte[] {1, 2, 3, 4, 5}; }
        };
        var data = new ProfilePublicKey.Data(at, key, new byte[] {9, 8, 7});
        emit("chat_session_update", new ServerboundChatSessionUpdatePacket(
            new RemoteChatSession.Data(new java.util.UUID(0x0123456789abcdefL, 0x0011223344556677L), data)));
        emit("chat_ack", new ServerboundChatAckPacket(300));
    }

    static HashedStack stack(net.minecraft.world.item.Item item, int count) {
        return new HashedStack.ActualItem(item.builtInRegistryHolder(), count, new HashedPatchMap(Map.of(), Set.of()));
    }

    static void containers() {
        for (ContainerInput input : ContainerInput.values()) {
            var changed = new Int2ObjectLinkedOpenHashMap<HashedStack>();
            changed.put(36, stack(Items.DIAMOND, 3));
            changed.put(9, HashedStack.EMPTY);
            var patch = new HashedPatchMap(Map.of(DataComponents.DAMAGE, 0x81020304), Set.of(DataComponents.LORE));
            var carried = new HashedStack.ActualItem(Items.DIAMOND_SWORD.builtInRegistryHolder(), 1, patch);
            emit("container_click_" + input.name().toLowerCase(), new ServerboundContainerClickPacket(
                2, 300, (short) -999, (byte) -1, input, changed, carried));
        }
        emit("container_button_click", new ServerboundContainerButtonClickPacket(4, 200));
        emit("container_close", new ServerboundContainerClosePacket(130));
        emit("select_trade", new ServerboundSelectTradePacket(130));
        emit("set_beacon_both", new ServerboundSetBeaconPacket(Optional.of(MobEffects.SPEED), Optional.of(MobEffects.REGENERATION)));
        emit("set_beacon_primary", new ServerboundSetBeaconPacket(Optional.of(MobEffects.HASTE), Optional.empty()));
        emit("edit_book_signed", new ServerboundEditBookPacket(40, List.of("one", "", "twö"), Optional.of("Saga")));
        emit("edit_book_draft", new ServerboundEditBookPacket(3, List.of(), Optional.empty()));
        emit("rename_item", new ServerboundRenameItemPacket("Excalibur ß"));
    }

    static void movement() {
        emit("accept_teleportation", new ServerboundAcceptTeleportationPacket(300, 1.5, 64.0, -2.25, 90.5f, -12.25f));
        emit("move_pos", new ServerboundMovePlayerPacket.Pos(1.5, 64.0, -2.25, true, true));
        emit("move_pos_rot", new ServerboundMovePlayerPacket.PosRot(-3000000.5, -64.0, 7.125, 270.5f, -90.0f, false, true));
        emit("move_rot", new ServerboundMovePlayerPacket.Rot(-45.5f, 33.0f, true, false));
        String[] keys = {"forward", "backward", "left", "right", "jump", "shift", "sprint"};
        for (int i = 0; i < keys.length; i++) {
            emit("player_input_" + keys[i], new ServerboundPlayerInputPacket(new Input(i == 0, i == 1, i == 2, i == 3, i == 4, i == 5, i == 6)));
        }
        for (var action : ServerboundPlayerCommandPacket.Action.values()) {
            var command = Jar.blank(ServerboundPlayerCommandPacket.class);
            Jar.set(command, "id", 1);
            Jar.set(command, "action", action);
            Jar.set(command, "data", 55);
            emit("player_command_" + action.name().toLowerCase(), command);
        }
        for (boolean flying : new boolean[] {true, false}) {
            var abilities = new Abilities();
            abilities.flying = flying;
            emit("abilities_" + flying, new ServerboundPlayerAbilitiesPacket(abilities));
        }
        var pose = PositionAndRotation.of(new Vec3(1.5, 64.0, -2.25), 90.5f, -12.25f);
        emit("move_vehicle", new ServerboundMoveVehiclePacket(pose, true));
    }

    static void actions() {
        var pos = new BlockPos(-5, -64, 77);
        for (var action : ServerboundPlayerActionPacket.Action.values()) {
            emit("player_action_" + action.name().toLowerCase(), new ServerboundPlayerActionPacket(action, pos, Direction.EAST, 300));
        }
        for (Direction face : Direction.values()) {
            emit("player_action_face_" + face.getName(), new ServerboundPlayerActionPacket(
                ServerboundPlayerActionPacket.Action.START_DESTROY_BLOCK, pos, face, 1));
            var hit = new BlockHitResult(new Vec3(-4.5, -63.0, 77.25), face, pos, false);
            emit("use_item_on_face_" + face.getName(), new ServerboundUseItemOnPacket(InteractionHand.MAIN_HAND, hit, 2));
        }
        var inside = new BlockHitResult(new Vec3(-4.5, -63.0, 77.25), Direction.UP, pos, true).hitBorder();
        emit("use_item_on_off", new ServerboundUseItemOnPacket(InteractionHand.OFF_HAND, inside, 300));
        emit("player_loaded", new ServerboundPlayerLoadedPacket());
        emit("custom_payload", new ServerboundCustomPayloadPacket(new BrandPayload("acacia-bridge")));
        for (var action : ServerboundClientCommandPacket.Action.values()) {
            emit("client_command_" + action.name().toLowerCase(), new ServerboundClientCommandPacket(action));
        }
    }
}
