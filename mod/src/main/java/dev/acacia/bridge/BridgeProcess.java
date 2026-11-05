package dev.acacia.bridge;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Executor;
import java.util.function.Consumer;

import com.google.gson.JsonObject;
import com.google.gson.JsonParseException;
import com.google.gson.JsonParser;

/** One running bridge child process and the threads reading its output. */
public final class BridgeProcess {
	private final Process process;
	private final BridgeEvents events;
	private final Executor clientThread;
	private volatile boolean ready;
	private volatile boolean killed;

	private BridgeProcess(Process process, BridgeEvents events, Executor clientThread) {
		this.process = process;
		this.events = events;
		this.clientThread = clientThread;
	}

	public static BridgeProcess start(Path binary, List<String> args, String token, BridgeEvents events, Executor clientThread) throws IOException {
		List<String> command = new ArrayList<>();
		command.add(binary.toString());
		command.addAll(args);
		AcaciaBridgeClient.LOGGER.info("Starting bridge: {}", String.join(" ", command));
		ProcessBuilder builder = new ProcessBuilder(command);
		builder.environment().put(BridgeLink.TOKEN_ENV, token);
		Process process = builder.start();
		BridgeProcess bridge = new BridgeProcess(process, events, clientThread);
		bridge.readLines(process.getInputStream(), "stdout", bridge::handleStdout);
		bridge.readLines(process.getErrorStream(), "stderr", line -> AcaciaBridgeClient.LOGGER.info("[bridge] {}", line));
		process.onExit().thenAccept(bridge::handleExit);
		return bridge;
	}

	private void handleExit(Process exited) {
		int code = exited.exitValue();
		AcaciaBridgeClient.LOGGER.info("Bridge exited with code {}", code);
		deliver(() -> events.onExit(code, ready));
	}

	public boolean isAlive() {
		return process.isAlive();
	}

	/** Kills the bridge and suppresses any events it has not delivered yet. */
	public void kill() {
		killed = true;
		if (process.isAlive()) {
			process.toHandle().descendants().forEach(ProcessHandle::destroy);
			process.destroy();
		}
	}

	private void readLines(InputStream stream, String name, Consumer<String> sink) {
		Thread thread = new Thread(() -> {
			try (BufferedReader reader = new BufferedReader(new InputStreamReader(stream, StandardCharsets.UTF_8))) {
				String line;
				while ((line = reader.readLine()) != null) {
					sink.accept(line);
				}
			} catch (IOException e) {
				if (!killed) {
					AcaciaBridgeClient.LOGGER.warn("Bridge {} closed", name, e);
				}
			}
		}, "acacia-bridge-" + name);
		thread.setDaemon(true);
		thread.start();
	}

	private void handleStdout(String line) {
		JsonObject json;
		try {
			json = JsonParser.parseString(line).getAsJsonObject();
		} catch (JsonParseException | IllegalStateException e) {
			AcaciaBridgeClient.LOGGER.info("[bridge] {}", line);
			return;
		}
		String event = string(json, "event");
		switch (event) {
			case "listening" -> {
				int port = json.get("port").getAsInt();
				ready = true;
				deliver(() -> events.onListening(port));
			}
			case "device_code" -> {
				String url = string(json, "url");
				String code = string(json, "code");
				deliver(() -> events.onDeviceCode(url, code));
			}
			case "signed_in" -> {
				String name = string(json, "name");
				deliver(() -> events.onSignedIn(name));
			}
			case "error" -> {
				String message = string(json, "message");
				deliver(() -> events.onError(message));
			}
			default -> AcaciaBridgeClient.LOGGER.info("[bridge] unknown event: {}", line);
		}
	}

	private void deliver(Runnable callback) {
		clientThread.execute(() -> {
			if (!killed) {
				callback.run();
			}
		});
	}

	private static String string(JsonObject json, String key) {
		return json.has(key) && !json.get(key).isJsonNull() ? json.get(key).getAsString() : "";
	}
}
