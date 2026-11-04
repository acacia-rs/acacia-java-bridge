package dev.acacia.bridge.forms;

import net.minecraft.client.gui.components.AbstractSliderButton;
import net.minecraft.network.chat.Component;

/** A Bedrock form slider: min to max in steps; the label shows the current value. */
final class FormSlider extends AbstractSliderButton {
	private final Component label;
	private final double min;
	private final double max;
	private final double step;

	FormSlider(int width, Component label, double min, double max, double step, double initial) {
		super(0, 0, width, 20, Component.empty(), max > min ? (initial - min) / (max - min) : 0);
		this.label = label;
		this.min = min;
		this.max = max;
		this.step = step;
		updateMessage();
	}

	double current() {
		double raw = min + value * (max - min);
		return step > 0 ? Math.min(max, min + Math.round((raw - min) / step) * step) : raw;
	}

	@Override
	protected void updateMessage() {
		if (label == null) {
			return; // the super constructor calls this before the fields are set
		}
		double v = current();
		String shown = v == Math.rint(v) ? Long.toString((long) v) : String.format("%.2f", v);
		setMessage(Component.empty().append(label).append(": " + shown));
	}

	@Override
	protected void applyValue() {
		value = max > min ? (current() - min) / (max - min) : 0;
	}
}
