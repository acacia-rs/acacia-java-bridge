package dev.acacia.bridge;

import java.net.URI;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.ConfirmLinkScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** Shown while the bridge starts or signs in; carries the device-code prompt with link and copy buttons. */
public final class BridgeStatusScreen extends Screen {
	private static final String KEY = AcaciaBridgeClient.MOD_ID + ".screen.";

	private final Screen parent;
	private Component message = Component.translatable(KEY + "starting");
	private String url;
	private String code;

	public BridgeStatusScreen(Screen parent, Component title) {
		super(title);
		this.parent = parent;
	}

	public void showDownloading() {
		message = Component.translatable(KEY + "downloading");
	}

	public void showDeviceCode(String url, String code) {
		this.url = url;
		this.code = code;
		message = Component.translatable(KEY + "device_code", url);
		rebuildWidgets();
	}

	public void showConnecting(String name) {
		url = code = null;
		message = Component.translatable(KEY + "connecting", name);
		rebuildWidgets();
	}

	@Override
	protected void init() {
		int x = width / 2 - 100;
		if (code != null) {
			addRenderableWidget(Button.builder(Component.translatable(KEY + "open_link"), ConfirmLinkScreen.confirmLink(this, URI.create(url)))
					.bounds(x, height / 2 + 16, 98, 20)
					.build());
			addRenderableWidget(Button.builder(Component.translatable(KEY + "copy_code"), b -> minecraft.keyboardHandler.setClipboard(code))
					.bounds(x + 102, height / 2 + 16, 98, 20)
					.build());
		}
		addRenderableWidget(Button.builder(CommonComponents.GUI_CANCEL, b -> onClose()).bounds(x, height / 2 + 40, 200, 20).build());
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float partialTick) {
		super.extractRenderState(graphics, mouseX, mouseY, partialTick);
		graphics.centeredText(font, title, width / 2, height / 2 - 40, 0xFFFFFFFF);
		graphics.centeredText(font, message, width / 2, height / 2 - 24, 0xFFA0A0A0);
		if (code != null) {
			graphics.centeredText(font, Component.literal(code), width / 2, height / 2 - 4, 0xFFFFFF55);
		}
	}

	@Override
	public void onClose() {
		BridgeSession.cancel(this);
		minecraft.gui.setScreen(parent);
	}
}
