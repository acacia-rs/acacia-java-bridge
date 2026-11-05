package dev.acacia.bridge.mixin;

import java.util.function.Supplier;

import com.mojang.authlib.GameProfile;
import dev.acacia.bridge.BridgeSkins;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.resources.SkinManager;
import net.minecraft.world.entity.player.PlayerSkin;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Redirect;

/**
 * Other players' skins must be Mojang-signed (`PlayerInfo.createSkinLookup` asks `createLookup` for secure skins
 * only). The bridge cannot sign, so profiles whose textures are all on its loopback endpoint skip that rule.
 */
@Mixin(PlayerInfo.class)
public class PlayerInfoSkinMixin {
	@Redirect(
		method = "createSkinLookup",
		at = @At(value = "INVOKE", target = "Lnet/minecraft/client/resources/SkinManager;createLookup(Lcom/mojang/authlib/GameProfile;Z)Ljava/util/function/Supplier;")
	)
	private static Supplier<PlayerSkin> acacia$allowUnsignedBridgeSkins(SkinManager manager, GameProfile profile, boolean requireSecure) {
		return manager.createLookup(profile, requireSecure && !BridgeSkins.isBridgeProfile(profile));
	}
}
