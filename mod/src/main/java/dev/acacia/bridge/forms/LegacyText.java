package dev.acacia.bridge.forms;

import net.minecraft.ChatFormatting;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.network.chat.Style;

/** Bedrock text with section-sign codes as a styled component. Codes only Bedrock has (minecoin colours) are dropped. */
final class LegacyText {
	private LegacyText() {
	}

	static MutableComponent parse(String text) {
		MutableComponent out = Component.empty();
		Style style = Style.EMPTY;
		StringBuilder run = new StringBuilder();
		for (int i = 0; i < text.length(); i++) {
			char c = text.charAt(i);
			if (c != '§' || i + 1 >= text.length()) {
				run.append(c);
				continue;
			}
			if (!run.isEmpty()) {
				out.append(Component.literal(run.toString()).withStyle(style));
				run.setLength(0);
			}
			ChatFormatting format = ChatFormatting.getByCode(Character.toLowerCase(text.charAt(++i)));
			if (format == ChatFormatting.RESET) {
				style = Style.EMPTY;
			} else if (format != null) {
				style = style.applyFormat(format);
			}
		}
		if (!run.isEmpty()) {
			out.append(Component.literal(run.toString()).withStyle(style));
		}
		return out;
	}
}
