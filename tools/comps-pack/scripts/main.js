// Items with data no command can set: `scriptevent comps:give` puts them in every player's inventory.
// Installed by tools/bds-comps.sh.
import { world, system, ItemStack } from "@minecraft/server";

const log = (s) => console.warn(`COMPS ${s}`);

function bundle() {
  const stack = new ItemStack("minecraft:bundle");
  const inside = stack.getComponent("minecraft:inventory").container;
  inside.addItem(new ItemStack("minecraft:diamond", 5));
  const apples = new ItemStack("minecraft:apple", 3);
  apples.nameTag = "Packed";
  inside.addItem(apples);
  return stack;
}

system.afterEvents.scriptEventReceive.subscribe(({ id }) => {
  if (id !== "comps:give") return;
  for (const player of world.getAllPlayers()) {
    try {
      player.getComponent("minecraft:inventory").container.addItem(bundle());
      log("gave");
    } catch (e) {
      log(`error ${e}`);
    }
  }
});
