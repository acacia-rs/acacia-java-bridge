package dev.acacia.bridge;

/** Callbacks for the bridge's stdout events. Always invoked on the client thread. */
public interface BridgeEvents {
	void onListening(int port);

	void onDeviceCode(String url, String code);

	/** The account is signed in; {@code name} is its gamertag. */
	void onSignedIn(String name);

	void onError(String message);

	/** The process ended; {@code ready} says whether it had reported "listening" first. */
	void onExit(int code, boolean ready);
}
