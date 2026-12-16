import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.UUID;
import com.mojang.datafixers.util.Pair;
import net.minecraft.core.BlockPos;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.game.*;
import net.minecraft.network.syncher.EntityDataAccessor;
import net.minecraft.network.syncher.SynchedEntityData.DataValue;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.entity.*;
import net.minecraft.world.entity.animal.sheep.Sheep;
import net.minecraft.world.entity.animal.wolf.Wolf;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.npc.villager.Villager;
import net.minecraft.world.entity.npc.villager.VillagerData;
import net.minecraft.world.entity.npc.villager.VillagerProfession;
import net.minecraft.world.entity.npc.villager.VillagerType;
import net.minecraft.world.inventory.MenuType;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.phys.Vec3;

/**
 * The clientbound frames the bridge must send for the Bedrock packets `java/jar_e2e` feeds it, built by the jar from
 * the same values (entity data through the vanilla classes' own accessors). Output is `java/jar_values/expected.txt`.
 */
public class Expected {
    static void emit(String label, Packet<?> packet) {
        Jar.emit(Jar.playClientbound, label, packet);
    }

    public static void main(String[] args) {
        Jar.start();
        entities();
        blocks();
        containers();
        player();
    }

    static <T> DataValue<T> value(EntityDataAccessor<T> accessor, T value) {
        return DataValue.create(accessor, value);
    }

    static <T> EntityDataAccessor<T> at(Class<?> type, String name) {
        return Jar.constant(type, name);
    }

    static void data(String label, int id, DataValue<?>... values) {
        emit(label, new ClientboundSetEntityDataPacket(id, List.of(values)));
    }

    /** The bridge's made-up UUID for a non-player entity: its marker, then Bedrock's unique id. */
    static void add(String label, int id, long unique, Vec3 at, float yaw, EntityType<?> type) {
        var uuid = new UUID(0xacac1a0000000000L, unique);
        emit(label, new ClientboundAddEntityPacket(id, uuid, at.x, at.y, at.z, 0, yaw, type, 0, Vec3.ZERO, yaw));
    }

    static <T> DataValue<Optional<Component>> name(Optional<Component> name) {
        return value(at(Entity.class, "DATA_CUSTOM_NAME"), name);
    }

    static DataValue<?>[] base(DataValue<?>... rest) {
        var all = new ArrayList<DataValue<?>>();
        all.add(value(Expected.<Byte>at(Entity.class, "DATA_SHARED_FLAGS_ID"), (byte) 0));
        all.add(name(Optional.empty()));
        all.add(value(Expected.<Boolean>at(Entity.class, "DATA_CUSTOM_NAME_VISIBLE"), false));
        all.addAll(List.of(rest));
        return all.toArray(DataValue[]::new);
    }

    static <T> net.minecraft.core.Holder<T> holder(ResourceKey<? extends net.minecraft.core.Registry<T>> registry, String name) {
        return Jar.access.lookupOrThrow(registry).getOrThrow(ResourceKey.create(registry, Identifier.withDefaultNamespace(name)));
    }

    static void entities() {
        add("sheep_add", 2, 9001, new Vec3(10.5, 100, -3.5), 90, EntityTypes.SHEEP);
        data("sheep_data", 2, base(
            value(Expected.<Boolean>at(AgeableMob.class, "DATA_BABY_ID"), false),
            value(Expected.<Byte>at(Sheep.class, "DATA_WOOL_ID"), (byte) 14)));
        data("sheep_changed", 2,
            name(Optional.of(Component.literal("Rex"))),
            value(Expected.<Boolean>at(Entity.class, "DATA_CUSTOM_NAME_VISIBLE"), true),
            value(Expected.<Boolean>at(AgeableMob.class, "DATA_BABY_ID"), true),
            value(Expected.<Byte>at(Sheep.class, "DATA_WOOL_ID"), (byte) (0x10 | 4)));
        // looking up, as Bedrock's byte angles: the yaw arrives as 315 (the same direction as -45), the pitch must be -45
        emit("sheep_moved", new ClientboundEntityPositionSyncPacket(2, PositionPath.of(new Vec3(12.25, 101, -4)), 315, -45, true));
        var head = Jar.blank(ClientboundRotateHeadPacket.class);
        Jar.set(head, "entityId", 2);
        Jar.set(head, "yHeadRot", net.minecraft.util.Mth.packDegrees(-45));
        emit("sheep_head", head);
        emit("sheep_delta", new ClientboundEntityPositionSyncPacket(2, PositionPath.of(new Vec3(13, 101, -4)), 90, -22.5f, true));

        add("wolf_add", 3, 9002, new Vec3(14.5, 100, -3.5), 90, EntityTypes.WOLF);
        data("wolf_data", 3, base(
            value(Expected.<Boolean>at(AgeableMob.class, "DATA_BABY_ID"), false),
            value(Expected.<Byte>at(TamableAnimal.class, "DATA_FLAGS_ID"), (byte) 5),
            value(at(Wolf.class, "DATA_VARIANT_ID"), holder(Registries.WOLF_VARIANT, "chestnut")),
            value(Expected.<Integer>at(Wolf.class, "DATA_COLLAR_COLOR"), 14)));

        add("villager_add", 4, 9003, new Vec3(16.5, 100, -3.5), 90, EntityTypes.VILLAGER);
        var villager = new VillagerData(holder(Registries.VILLAGER_TYPE, "desert"), holder(Registries.VILLAGER_PROFESSION, "librarian"), 3);
        data("villager_data", 4, base(
            value(Expected.<Boolean>at(AgeableMob.class, "DATA_BABY_ID"), false),
            value(at(Villager.class, "DATA_VILLAGER_DATA"), villager)));

        add("item_add", 5, 9004, new Vec3(18.5, 100, -3.5), 0, EntityTypes.ITEM);
        data("item_data", 5, base(value(at(ItemEntity.class, "DATA_ITEM"), new ItemStack(Items.DIAMOND, 5))));

        add("zombie_add", 6, 9005, new Vec3(20.5, 100, -3.5), 90, EntityTypes.ZOMBIE);
        emit("zombie_holds", new ClientboundSetEquipmentPacket(6, List.of(Pair.of(EquipmentSlot.MAINHAND, new ItemStack(Items.DIAMOND_SWORD)))));
        emit("zombie_removed", new ClientboundRemoveEntitiesPacket(6));
    }

    /** Positions are relative to the column the script spawns the player in; see `jar_e2e/blocks.rs`. */
    static void blocks() {
        emit("block_stone", new ClientboundBlockUpdatePacket(new BlockPos(-3, -60, 5), Blocks.STONE.defaultBlockState()));
        var section = Jar.blank(ClientboundSectionBlocksUpdatePacket.class);
        Jar.set(section, "sectionPos", SectionPos.of(-1, -4, 0));
        BlockPos[] cells = {new BlockPos(-2, -60, 4), new BlockPos(-14, -60, 6), new BlockPos(-7, -55, 6)};
        short[] positions = new short[cells.length];
        for (int i = 0; i < cells.length; i++) {
            positions[i] = SectionPos.sectionRelativePos(cells[i]);
        }
        Jar.set(section, "positions", positions);
        Jar.set(section, "states", new net.minecraft.world.level.block.state.BlockState[] {
            Blocks.DIAMOND_BLOCK.defaultBlockState(), Blocks.OAK_PLANKS.defaultBlockState(), Blocks.GLASS.defaultBlockState(),
        });
        emit("block_section", section);
    }

    static void containers() {
        emit("slot_diamonds", new ClientboundContainerSetSlotPacket(0, 2, 36, new ItemStack(Items.DIAMOND, 3)));
        emit("slot_iron", new ClientboundContainerSetSlotPacket(0, 3, 9, new ItemStack(Items.IRON_INGOT, 64)));
        emit("chest_screen", new ClientboundOpenScreenPacket(1, MenuType.GENERIC_9x3, Component.translatable("container.chest")));
        var slots = new ArrayList<ItemStack>(java.util.Collections.nCopies(63, ItemStack.EMPTY));
        slots.set(0, new ItemStack(Items.EMERALD, 7));
        slots.set(26, new ItemStack(Items.APPLE, 2));
        slots.set(27, new ItemStack(Items.IRON_INGOT, 64));
        slots.set(54, new ItemStack(Items.DIAMOND, 3));
        emit("chest_content", new ClientboundContainerSetContentPacket(1, 1, slots, ItemStack.EMPTY));
    }

    static void player() {
        var there = new PositionMoveRotation(new Vec3(4.5, -60, 4.5), Vec3.ZERO, 90, 30);
        emit("correction", new ClientboundPlayerPositionPacket(2, there, Set.of()));
        emit("knockback",new ClientboundSetEntityMotionPacket(1, new Vec3(0.25f, 0.4f, -0.5f)));
    }
}
