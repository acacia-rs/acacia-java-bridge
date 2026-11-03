package dev.acacia.bridge;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** Bedrock server address and offline username, then Join. */
public final class BedrockJoinScreen extends Screen {
	private static final int FIELD_WIDTH = 200;

	private final Screen parent;
	private final BridgeConfig config = BridgeConfig.load();
	private EditBox address;
	private EditBox username;
	private Button join;

	public BedrockJoinScreen(Screen parent) {
		super(Component.translatable(AcaciaBridgeClient.MOD_ID + ".screen.join"));
		this.parent = parent;
	}

	@Override
	protected void init() {
		int x = width / 2 - FIELD_WIDTH / 2;
		int y = height / 4;
		address = field(x, y + 16, "address", config.address(), 255);
		username = field(x, y + 56, "username", config.username(), 16);
		join = addRenderableWidget(Button.builder(Component.translatable(AcaciaBridgeClient.MOD_ID + ".screen.join_button"), b -> join())
				.bounds(x, y + 90, FIELD_WIDTH, 20)
				.build());
		addRenderableWidget(Button.builder(CommonComponents.GUI_CANCEL, b -> onClose())
				.bounds(x, y + 114, FIELD_WIDTH, 20)
				.build());
		setInitialFocus(address);
		updateJoinButton();
	}

	private EditBox field(int x, int y, String key, String value, int maxLength) {
		EditBox box = new EditBox(font, x, y, FIELD_WIDTH, 20, Component.translatable(AcaciaBridgeClient.MOD_ID + ".screen." + key));
		box.setMaxLength(maxLength);
		box.setValue(value);
		box.setResponder(text -> updateJoinButton());
		return addRenderableWidget(box);
	}

	private void updateJoinButton() {
		if (join != null) {
			join.active = !address.getValue().isBlank() && !username.getValue().isBlank();
		}
	}

	private void join() {
		String server = address.getValue().trim();
		String name = username.getValue().trim();
		config.saveLastJoin(server, name);
		BridgeSession.start(minecraft, parent, server, name);
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float partialTick) {
		super.extractRenderState(graphics, mouseX, mouseY, partialTick);
		graphics.centeredText(font, title, width / 2, 20, 0xFFFFFFFF);
		graphics.text(font, address.getMessage(), address.getX(), address.getY() - 11, 0xFFA0A0A0);
		graphics.text(font, username.getMessage(), username.getX(), username.getY() - 11, 0xFFA0A0A0);
	}

	@Override
	public void onClose() {
		minecraft.gui.setScreen(parent);
	}
}
