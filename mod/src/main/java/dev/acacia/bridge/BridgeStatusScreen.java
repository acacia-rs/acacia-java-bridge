package dev.acacia.bridge;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** Shown while the bridge starts; carries the device-code prompt for online accounts. */
public final class BridgeStatusScreen extends Screen {
	private final Screen parent;
	private Component message = Component.translatable(AcaciaBridgeClient.MOD_ID + ".screen.starting");

	public BridgeStatusScreen(Screen parent, String server) {
		super(Component.literal(server));
		this.parent = parent;
	}

	public void showDeviceCode(String url, String code) {
		message = Component.translatable(AcaciaBridgeClient.MOD_ID + ".screen.device_code", url, code);
	}

	@Override
	protected void init() {
		addRenderableWidget(Button.builder(CommonComponents.GUI_CANCEL, b -> onClose())
				.bounds(width / 2 - 100, height / 2 + 40, 200, 20)
				.build());
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float partialTick) {
		super.extractRenderState(graphics, mouseX, mouseY, partialTick);
		graphics.centeredText(font, title, width / 2, height / 2 - 30, 0xFFFFFFFF);
		graphics.centeredText(font, message, width / 2, height / 2 - 10, 0xFFA0A0A0);
	}

	@Override
	public void onClose() {
		BridgeSession.cancel(this);
		minecraft.gui.setScreen(parent);
	}
}
