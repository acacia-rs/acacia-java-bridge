package dev.acacia.bridge.mixin;

import com.mojang.authlib.services.MinecraftServicesDiscoveryService;
import dev.acacia.bridge.BridgeSkins;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * The client only downloads skins from Mojang's texture hosts (the signature is not checked, the host is).
 * The bridge serves Bedrock skins from its own loopback endpoint, so allow exactly that URL shape.
 */
@Mixin(value = MinecraftServicesDiscoveryService.class, remap = false)
public class SkinDomainMixin {
	@Inject(method = "isAllowedTextureDomain", at = @At("HEAD"), cancellable = true)
	private void acacia$allowBridgeSkins(String url, CallbackInfoReturnable<Boolean> cir) {
		if (BridgeSkins.isBridgeUrl(url)) {
			cir.setReturnValue(true);
		}
	}
}
