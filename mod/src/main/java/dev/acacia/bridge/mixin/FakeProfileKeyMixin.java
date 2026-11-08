package dev.acacia.bridge.mixin;

import dev.acacia.bridge.TestProfileKeys;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ProfileKeyPairManager;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Test hook: profile keys made locally, see {@link TestProfileKeys}. Inert unless ACACIA_TEST_FAKE_PROFILE_KEY is set. */
@Mixin(Minecraft.class)
public class FakeProfileKeyMixin {
	@Inject(method = "getProfileKeyPairManager", at = @At("HEAD"), cancellable = true)
	private void acacia$fakeProfileKeys(CallbackInfoReturnable<ProfileKeyPairManager> cir) {
		if (TestProfileKeys.enabled()) {
			cir.setReturnValue(TestProfileKeys.manager());
		}
	}
}
