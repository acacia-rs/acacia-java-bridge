package dev.acacia.bridge.mixin;

import java.util.regex.Pattern;

import com.mojang.authlib.services.MinecraftServicesDiscoveryService;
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
	private static final Pattern BRIDGE_SKIN = Pattern.compile("^http://127\\.0\\.0\\.1:\\d{1,5}/acacia-skin/[0-9a-f]{16}\\.png$");

	@Inject(method = "isAllowedTextureDomain", at = @At("HEAD"), cancellable = true)
	private void acacia$allowBridgeSkins(String url, CallbackInfoReturnable<Boolean> cir) {
		if (url != null && BRIDGE_SKIN.matcher(url).matches()) {
			cir.setReturnValue(true);
		}
	}
}
