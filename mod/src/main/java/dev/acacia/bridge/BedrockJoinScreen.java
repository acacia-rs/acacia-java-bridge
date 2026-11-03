package dev.acacia.bridge;

import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.CycleButton;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** Bedrock server address and the account to join with (a saved one, or offline under a name), then Join. */
public final class BedrockJoinScreen extends Screen {
	private static final String KEY = AcaciaBridgeClient.MOD_ID + ".screen.";
	private static final int FIELD_WIDTH = 200;

	private final Screen parent;
	private final BridgeConfig config = BridgeConfig.load();
	private EditBox address;
	/** Empty: offline. */
	private CycleButton<Optional<BridgeConfig.SavedAccount>> account;
	private EditBox username;
	private Button join;

	public BedrockJoinScreen(Screen parent) {
		super(Component.translatable(KEY + "join"));
		this.parent = parent;
	}

	@Override
	protected void init() {
		int x = width / 2 - FIELD_WIDTH / 2;
		int y = height / 4;
		address = field(x, y + 16, "address", address == null ? config.address() : address.getValue(), 255);
		List<Optional<BridgeConfig.SavedAccount>> choices = new ArrayList<>();
		BridgeConfig.load().accounts().forEach(a -> choices.add(Optional.of(a)));
		choices.add(Optional.empty());
		Optional<BridgeConfig.SavedAccount> initial = choices.stream()
				.filter(c -> c.map(a -> a.id().equals(config.lastAccount())).orElse(config.lastAccount().isEmpty()))
				.findFirst()
				.orElse(choices.getFirst());
		account = addRenderableWidget(CycleButton.<Optional<BridgeConfig.SavedAccount>>builder(BedrockJoinScreen::accountLabel, initial)
				.withValues(choices)
				.create(x, y + 46, FIELD_WIDTH - 64, 20, Component.translatable(KEY + "account"), (b, v) -> updateWidgets()));
		addRenderableWidget(Button.builder(Component.translatable(KEY + "accounts_button"), b -> minecraft.gui.setScreen(new AccountsScreen(this)))
				.bounds(x + FIELD_WIDTH - 60, y + 46, 60, 20)
				.build());
		username = field(x, y + 82, "username", config.username(), 16);
		join = addRenderableWidget(Button.builder(Component.translatable(KEY + "join_button"), b -> join()).bounds(x, y + 110, FIELD_WIDTH, 20).build());
		addRenderableWidget(Button.builder(CommonComponents.GUI_CANCEL, b -> onClose()).bounds(x, y + 134, FIELD_WIDTH, 20).build());
		setInitialFocus(address);
		updateWidgets();
	}

	private static Component accountLabel(Optional<BridgeConfig.SavedAccount> choice) {
		return choice.<Component>map(a -> Component.literal(a.name())).orElse(Component.translatable(KEY + "offline"));
	}

	private EditBox field(int x, int y, String key, String value, int maxLength) {
		EditBox box = new EditBox(font, x, y, FIELD_WIDTH, 20, Component.translatable(KEY + key));
		box.setMaxLength(maxLength);
		box.setValue(value);
		box.setResponder(text -> updateWidgets());
		return addRenderableWidget(box);
	}

	private boolean offline() {
		return account.getValue().isEmpty();
	}

	private void updateWidgets() {
		if (join == null) {
			return;
		}
		username.visible = offline();
		join.active = !address.getValue().isBlank() && (!offline() || !username.getValue().isBlank());
	}

	private void join() {
		String server = address.getValue().trim();
		String name = username.getValue().trim();
		String accountId = account.getValue().map(BridgeConfig.SavedAccount::id).orElse(null);
		config.saveLastJoin(server, name, accountId == null ? "" : accountId);
		BridgeSession.join(minecraft, parent, server, accountId, name);
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float partialTick) {
		super.extractRenderState(graphics, mouseX, mouseY, partialTick);
		graphics.centeredText(font, title, width / 2, 20, 0xFFFFFFFF);
		graphics.text(font, address.getMessage(), address.getX(), address.getY() - 11, 0xFFA0A0A0);
		if (username.visible) {
			graphics.text(font, username.getMessage(), username.getX(), username.getY() - 11, 0xFFA0A0A0);
		}
	}

	@Override
	public void onClose() {
		minecraft.gui.setScreen(parent);
	}
}
