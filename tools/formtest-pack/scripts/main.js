// Replaces acacia's formtest main.js (tools/bds-forms.sh copies it in): same four forms, but the first has image
// buttons (path and url) and enough buttons to scroll. ICON_URL is served by tools/qa-shots.sh.
import { world, system, BlockPermutation } from "@minecraft/server";
import { ActionFormData, MessageFormData, ModalFormData } from "@minecraft/server-ui";

const ICON_URL = "http://127.0.0.1:19199/icon.png";
const log = (s) => console.warn(`FORMTEST ${s}`);

async function run(player) {
  const form = new ActionFormData().title("Shop").body("Pick one").header("Top")
    .button("Apple", "textures/items/apple").button("Sword", "textures/items/diamond_sword")
    .button("Remote", ICON_URL).divider();
  for (let i = 1; i <= 12; i++) form.button(`Plain ${i}`);
  const a = await form.show(player);
  log(`action canceled=${a.canceled} selection=${a.selection}`);
  const m = await new MessageFormData().title("Sure?").body("Really").button1("Yes").button2("No").show(player);
  log(`modal canceled=${m.canceled} selection=${m.selection}`);
  const c = await new ModalFormData()
    .title("Pay")
    .label("Send money")
    .textField("Player", "name")
    .toggle("Anonymous", { defaultValue: true })
    .slider("Amount", 1, 100, { valueStep: 1, defaultValue: 5 })
    .dropdown("Currency", ["coins", "gems"], { defaultValueIndex: 1 })
    .show(player);
  log(`custom canceled=${c.canceled} values=${JSON.stringify(c.formValues)}`);
  const d = await new ModalFormData().title("Esc me").textField("Note", "x").show(player);
  log(`customesc canceled=${d.canceled} reason=${d.cancelationReason}`);
  const x = await new ActionFormData().title("Close me").body("").button("x").show(player);
  log(`close canceled=${x.canceled} reason=${x.cancelationReason}`);
  world.sendMessage("§aFORMTEST done");
  placeBlockEntities(player.dimension);
  player.onScreenDisplay.setActionBar("FORMTEST actionbar");
}

// Block entities need text only scripts can set: a sign with two lines and a banner, in front of the spawn.
function placeBlockEntities(dim) {
  const facingPlayer = (type) => BlockPermutation.resolve(type, { ground_sign_direction: 8 });
  const sign = dim.getBlock({ x: 0, y: -60, z: 3 });
  sign.setPermutation(facingPlayer("minecraft:standing_sign"));
  dim.getBlock({ x: 2, y: -60, z: 3 }).setPermutation(facingPlayer("minecraft:standing_banner"));
  system.runTimeout(() => {
    sign.getComponent("minecraft:sign").setText("Hello\nJava QA");
    log("blockentities placed");
  }, 10);
}

world.afterEvents.playerSpawn.subscribe(({ player, initialSpawn }) => {
  if (!initialSpawn) return;
  system.runTimeout(() => run(player).catch((e) => log(`error ${e}`)), 60);
});
