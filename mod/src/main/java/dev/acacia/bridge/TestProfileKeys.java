package dev.acacia.bridge;

import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.time.Instant;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;

import net.minecraft.client.multiplayer.ProfileKeyPairManager;
import net.minecraft.world.entity.player.ProfileKeyPair;
import net.minecraft.world.entity.player.ProfilePublicKey;

/**
 * Test hook (env ACACIA_TEST_FAKE_PROFILE_KEY): a locally made RSA key pair stands in for the Mojang-signed profile keys the
 * offline client lacks, so it signs chat and sends a ChatSessionUpdate like a signed-in one. The key signature is junk; only
 * a server that validates it (the bridge does not) would notice. See docs/DESIGN.md, Secure chat.
 */
public final class TestProfileKeys {
	private TestProfileKeys() {}

	public static boolean enabled() {
		return System.getenv("ACACIA_TEST_FAKE_PROFILE_KEY") != null;
	}

	public static ProfileKeyPairManager manager() {
		ProfileKeyPair pair = generate();
		return new ProfileKeyPairManager() {
			@Override
			public CompletableFuture<Optional<ProfileKeyPair>> prepareKeyPair() {
				return CompletableFuture.completedFuture(Optional.of(pair));
			}

			@Override
			public boolean shouldRefreshKeyPair() {
				return false;
			}
		};
	}

	private static ProfileKeyPair generate() {
		try {
			KeyPairGenerator generator = KeyPairGenerator.getInstance("RSA");
			generator.initialize(2048);
			KeyPair keys = generator.generateKeyPair();
			Instant now = Instant.now();
			ProfilePublicKey.Data data = new ProfilePublicKey.Data(now.plusSeconds(86400), keys.getPublic(), new byte[256]);
			return new ProfileKeyPair(keys.getPrivate(), new ProfilePublicKey(data), now.plusSeconds(43200));
		} catch (java.security.GeneralSecurityException e) {
			throw new IllegalStateException(e);
		}
	}
}
