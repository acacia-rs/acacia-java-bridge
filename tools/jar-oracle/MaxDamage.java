import java.util.HashMap;
import java.util.Map;
import net.minecraft.SharedConstants;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.Bootstrap;

/** Prints "<item id>\t<max damage>" for every item whose initial components carry MAX_DAMAGE, in item registry order. */
public class MaxDamage {
    public static void main(String[] args) {
        java.io.PrintStream out = System.out;
        java.io.PrintStream err = System.err;
        try {
            SharedConstants.tryDetectVersion();
            Bootstrap.bootStrap();
            Map<Identifier, Integer> max = new HashMap<>();
            var lookup = VanillaRegistries.createWorldLookup();
            for (var pending : BuiltInRegistries.DATA_COMPONENT_INITIALIZERS.build(lookup)) {
                if (!pending.key().equals(Registries.ITEM)) continue;
                pending.forEach((holder, map) -> {
                    Integer damage = (Integer) map.get(DataComponents.MAX_DAMAGE);
                    if (damage != null) max.put(holder.key().identifier(), damage);
                });
            }
            for (var item : BuiltInRegistries.ITEM) {
                Identifier id = BuiltInRegistries.ITEM.getKey(item);
                if (max.containsKey(id)) out.println(id + "\t" + max.get(id));
            }
        } catch (Throwable e) {
            e.printStackTrace(err);
        }
    }
}
