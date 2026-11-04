package dev.acacia.bridge.forms;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import dev.acacia.bridge.AcaciaBridgeClient;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.CycleButton;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.components.MultiLineTextWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** A Bedrock server form (simple, modal or custom) as a scrolling column of widgets; answers go back over {@link FormPayload}. */
final class FormScreen extends Screen {
	private static final int WIDTH = 220;
	private static final int GAP = 4;
	private static final int TOP = 32;

	private record Row(AbstractWidget widget, int height, int gapAfter) {
	}

	private final int id;
	private final String type;
	private final JsonObject form;
	private final List<Row> rows = new ArrayList<>();
	private final List<Supplier<JsonElement>> values = new ArrayList<>();
	private int scroll;
	private int contentHeight;
	private boolean answered;

	FormScreen(JsonObject form) {
		super(LegacyText.parse(form.get("title").getAsString()));
		this.form = form;
		this.id = form.get("id").getAsInt();
		this.type = form.get("type").getAsString();
	}

	@Override
	protected void init() {
		if (rows.isEmpty()) {
			build();
		}
		rows.forEach(r -> addRenderableWidget(r.widget));
		layout();
	}

	private void build() {
		if (form.has("content") && !form.get("content").getAsString().isEmpty()) {
			text(form.get("content").getAsString());
		}
		switch (type) {
			case "simple" -> form.getAsJsonArray("items").forEach(item -> item(item.getAsJsonObject()));
			case "modal" -> {
				button(form.get("yes").getAsString(), reply("modal", new JsonPrimitive(true)));
				button(form.get("no").getAsString(), reply("modal", new JsonPrimitive(false)));
			}
			default -> {
				form.getAsJsonArray("items").forEach(item -> item(item.getAsJsonObject()));
				button(CommonComponents.GUI_DONE.getString(), this::submit);
			}
		}
	}

	private void item(JsonObject e) {
		String label = e.has("text") ? e.get("text").getAsString() : "";
		switch (e.get("type").getAsString()) {
			case "button" -> button(label, reply("button", e.get("index")));
			case "label" -> text(label);
			case "header" -> text("§l" + label);
			case "divider" -> rows.add(new Row(new MultiLineTextWidget(Component.literal("—".repeat(24)), font).setMaxWidth(WIDTH).setCentered(true), font.lineHeight, GAP));
			case "input" -> input(e, label);
			case "toggle" -> toggle(e, label);
			case "slider" -> slider(e, label);
			default -> choice(e, label);
		}
	}

	private void text(String legacy) {
		MultiLineTextWidget widget = new MultiLineTextWidget(LegacyText.parse(legacy), font).setMaxWidth(WIDTH);
		rows.add(new Row(widget, widget.getHeight(), GAP));
	}

	private void button(String label, Runnable action) {
		rows.add(new Row(Button.builder(LegacyText.parse(label), b -> action.run()).bounds(0, 0, WIDTH, 20).build(), 20, GAP));
	}

	private void input(JsonObject e, String label) {
		text(label);
		EditBox box = new EditBox(font, 0, 0, WIDTH, 20, LegacyText.parse(label));
		box.setMaxLength(512);
		box.setHint(LegacyText.parse(e.get("placeholder").getAsString()));
		box.setValue(e.get("default").getAsString());
		rows.add(new Row(box, 20, GAP));
		values.add(() -> new JsonPrimitive(box.getValue()));
	}

	private void toggle(JsonObject e, String label) {
		CycleButton<Boolean> button = CycleButton.onOffBuilder(e.get("default").getAsBoolean()).create(0, 0, WIDTH, 20, LegacyText.parse(label));
		rows.add(new Row(button, 20, GAP));
		values.add(() -> new JsonPrimitive(button.getValue()));
	}

	private void slider(JsonObject e, String label) {
		FormSlider slider = new FormSlider(WIDTH, LegacyText.parse(label), e.get("min").getAsDouble(), e.get("max").getAsDouble(),
				e.get("step").getAsDouble(), e.get("default").getAsDouble());
		rows.add(new Row(slider, 20, GAP));
		values.add(() -> new JsonPrimitive(slider.current()));
	}

	private void choice(JsonObject e, String label) {
		JsonArray options = e.getAsJsonArray("options");
		List<Integer> indexes = new ArrayList<>();
		for (int i = 0; i < options.size(); i++) {
			indexes.add(i);
		}
		CycleButton<Integer> button = CycleButton.<Integer>builder(i -> LegacyText.parse(options.get(i).getAsString()), e.get("default").getAsInt())
				.withValues(indexes)
				.create(0, 0, WIDTH, 20, LegacyText.parse(label));
		rows.add(new Row(button, 20, GAP));
		values.add(() -> new JsonPrimitive(button.getValue()));
	}

	private Runnable reply(String key, JsonElement value) {
		return () -> {
			JsonObject reply = new JsonObject();
			reply.add(key, value);
			answer(reply);
		};
	}

	private void submit() {
		JsonArray out = new JsonArray();
		values.forEach(v -> out.add(v.get()));
		JsonObject reply = new JsonObject();
		reply.add("values", out);
		answer(reply);
	}

	private void answer(JsonObject reply) {
		answered = true;
		reply.addProperty("id", id);
		FormPayload.send(reply);
		minecraft.gui.setScreen(null);
	}

	void closedByServer() {
		answered = true;
		minecraft.gui.setScreen(null);
	}

	/** Esc, or any other screen taking over: the X button. */
	@Override
	public void removed() {
		if (!answered) {
			answered = true;
			JsonObject reply = new JsonObject();
			reply.addProperty("id", id);
			reply.addProperty("close", true);
			FormPayload.send(reply);
		}
	}

	private int viewportHeight() {
		return height - TOP - 12;
	}

	private void layout() {
		int x = (width - WIDTH) / 2;
		int y = TOP;
		for (Row row : rows) {
			row.widget.setX(x);
			row.widget.setY(y - scroll);
			row.widget.visible = y - scroll >= TOP && y - scroll + row.height <= TOP + viewportHeight();
			y += row.height + row.gapAfter;
		}
		contentHeight = y - TOP;
		scroll = Math.max(0, Math.min(scroll, contentHeight - viewportHeight()));
	}

	@Override
	public boolean mouseScrolled(double x, double y, double scrollX, double scrollY) {
		scroll = Math.max(0, Math.min(scroll - (int) (scrollY * 20), Math.max(0, contentHeight - viewportHeight())));
		layout();
		return true;
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float partialTick) {
		super.extractRenderState(graphics, mouseX, mouseY, partialTick);
		graphics.centeredText(font, title, width / 2, 14, 0xFFFFFFFF);
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
