package dev.acacia.bridge.forms;

import net.minecraft.client.gui.GuiGraphicsExtractor;

/** Geometry and drawing of the form screen's scroll bar; scroll is in content pixels. */
record FormScrollBar(int x, int top, int viewport, int content) {
	static final int WIDTH = 6;

	boolean active() {
		return content > viewport;
	}

	boolean contains(double mx, double my) {
		return active() && mx >= x && mx < x + WIDTH && my >= top && my < top + viewport;
	}

	private int thumbHeight() {
		return Math.max(16, viewport * viewport / content);
	}

	/** The scroll that centres the thumb on a mouse y. */
	int scrollFor(double my) {
		double fraction = (my - top - thumbHeight() / 2.0) / (viewport - thumbHeight());
		return (int) Math.round(Math.max(0, Math.min(1, fraction)) * (content - viewport));
	}

	void render(GuiGraphicsExtractor graphics, int scroll) {
		if (!active()) {
			return;
		}
		graphics.fill(x, top, x + WIDTH, top + viewport, 0x80000000);
		int thumbTop = top + (viewport - thumbHeight()) * scroll / (content - viewport);
		graphics.fill(x + 1, thumbTop, x + WIDTH - 1, thumbTop + thumbHeight(), 0xFFC0C0C0);
	}
}
