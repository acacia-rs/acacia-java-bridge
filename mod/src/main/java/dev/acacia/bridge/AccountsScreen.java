package dev.acacia.bridge;

import java.util.List;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** Saved Bedrock accounts: add (device-code sign-in through the bridge) and remove. */
public final class AccountsScreen extends Screen {
	private static final String KEY = AcaciaBridgeClient.MOD_ID + ".screen.";
	private static final int WIDTH = 200;
	private static final int ROW = 24;
	// TODO: a scrolling list once more accounts than this need showing
	private static final int MAX_ROWS = 6;

	private final Screen parent;

	public AccountsScreen(Screen parent) {
		super(Component.translatable(KEY + "accounts"));
		this.parent = parent;
	}

	@Override
	protected void init() {
		int x = width / 2 - WIDTH / 2;
		int y = 40;
		List<BridgeConfig.SavedAccount> accounts = BridgeConfig.load().accounts();
		for (BridgeConfig.SavedAccount account : accounts.subList(0, Math.min(accounts.size(), MAX_ROWS))) {
			Button name = addRenderableWidget(Button.builder(Component.literal(account.name()), b -> {}).bounds(x, y, WIDTH - 64, 20).build());
			name.active = false;
			addRenderableWidget(Button.builder(Component.translatable(KEY + "remove"), b -> remove(account)).bounds(x + WIDTH - 60, y, 60, 20).build());
			y += ROW;
		}
		Button add = addRenderableWidget(Button.builder(Component.translatable(KEY + "add_account"), b -> BridgeSession.signIn(minecraft, this))
				.bounds(x, y + 8, WIDTH, 20)
				.build());
		add.active = accounts.size() < MAX_ROWS;
		addRenderableWidget(Button.builder(CommonComponents.GUI_DONE, b -> onClose()).bounds(x, y + 32, WIDTH, 20).build());
	}

	private void remove(BridgeConfig.SavedAccount account) {
		BridgeConfig.load().removeAccount(account.id());
		rebuildWidgets();
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float partialTick) {
		super.extractRenderState(graphics, mouseX, mouseY, partialTick);
		graphics.centeredText(font, title, width / 2, 20, 0xFFFFFFFF);
	}

	@Override
	public void onClose() {
		minecraft.gui.setScreen(parent);
	}
}
