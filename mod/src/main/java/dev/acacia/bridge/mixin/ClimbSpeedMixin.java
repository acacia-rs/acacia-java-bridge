package dev.acacia.bridge.mixin;

import dev.acacia.bridge.BridgeClient;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.Constant;
import org.spongepowered.asm.mixin.injection.ModifyConstant;

/**
 * Bedrock's climb moves 0.2 a tick; the Java client sets 0.2 before gravity, so it climbs at (0.2 - gravity) * 0.98
 * and a long climb drifts blocks away from the bridge's player. Set the pre-gravity speed that lands on 0.2.
 */
@Mixin(LivingEntity.class)
public abstract class ClimbSpeedMixin {
	@ModifyConstant(method = "handleRelativeFrictionAndCalculateMovement", constant = @Constant(doubleValue = 0.2))
	private double acacia$bedrockClimbSpeed(double vanilla) {
		// scaffolding measured worse with it (raw drift 2 -> 5 blocks): acacia's scaffold climb is not 0.2
		if (!((Object) this instanceof LocalPlayer) || !BridgeClient.connectedToBridge() || ((Entity) (Object) this).getInBlockState().is(Blocks.SCAFFOLDING)) {
			return vanilla;
		}
		return (vanilla + this.getEffectiveGravity()) / 0.98;
	}

	@Shadow
	protected abstract double getEffectiveGravity();}
