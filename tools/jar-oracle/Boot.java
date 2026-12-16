import java.util.List;
import java.util.concurrent.Executor;
import net.minecraft.SharedConstants;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;

/** What the jar's classes need before use: bootstrapped registries, the vanilla data-pack registries, bound item components. */
final class Boot {
    private Boot() {}

    /** The registries a client holds in play: the static ones plus the vanilla data-pack ones; item components are bound. */
    static RegistryAccess.Frozen start() throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        RegistryAccess.Frozen fixed = RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY);
        var jar = java.nio.file.FileSystems.newFileSystem(java.nio.file.Path.of(System.getProperty("mc.jar")));
        var info = new net.minecraft.server.packs.PackLocationInfo("vanilla", net.minecraft.network.chat.Component.literal("vanilla"), net.minecraft.server.packs.repository.PackSource.BUILT_IN, java.util.Optional.empty());
        var resources = new MultiPackResourceManager(PackType.SERVER_DATA, List.<net.minecraft.server.packs.PackResources>of(new net.minecraft.server.packs.PathPackResources(info, jar.getPath("/"))));
        var pendingTags = net.minecraft.tags.TagLoader.loadTagsForExistingRegistries(resources, fixed);
        List<HolderLookup.RegistryLookup<?>> lookups = net.minecraft.tags.TagLoader.buildUpdatedLookups(fixed, pendingTags);
        Executor direct = Runnable::run;
        RegistryAccess.Frozen loaded = RegistryDataLoader.load(resources, lookups, RegistryDataLoader.WORLD_REGISTRIES, direct).get();
        RegistryAccess.Frozen all = new net.minecraft.core.LayeredRegistryAccess<>(List.of(0, 1)).replaceFrom(0, fixed).replaceFrom(1, loaded).compositeAccess();
        pendingTags.forEach(Registry.PendingTags::apply);
        net.minecraft.tags.TagLoader.loadTagsForExistingRegistries(resources, loaded).forEach(Registry.PendingTags::apply);
        for (var pending : BuiltInRegistries.DATA_COMPONENT_INITIALIZERS.build(all)) pending.apply();
        return all;
    }
}
