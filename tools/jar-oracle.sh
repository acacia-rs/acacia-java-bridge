#!/bin/bash
# Runs a tool class from tools/jar-oracle/ against the real 26.3 client jar. Default FrameOracle decodes frames; stdin:
# "<clientbound|serverbound> <label> <hex>" lines. `jar-oracle.sh MaxDamage` dumps item max damage.
# The libraries are the ones mojang_minecraft_info.json lists, found in the gradle cache.
JAR=${MC_JAR:-$HOME/.gradle/caches/fabric-loom/26.3/minecraft-merged.jar}
JAVA=${JAVA_HOME:-$HOME/.jdks/temurin-25}/bin/java
G=$HOME/.gradle/caches/modules-2/files-2.1
lib() { find "$G/$1" -name "$2" ! -name '*sources*' | head -1; }
CP=$JAR
for spec in io.netty/netty-buffer/4.2.16.Final io.netty/netty-common/4.2.16.Final io.netty/netty-codec-base/4.2.16.Final \
    io.netty/netty-transport/4.2.16.Final io.netty/netty-handler/4.2.16.Final io.netty/netty-resolver/4.2.16.Final \
    com.mojang/datafixerupper/10.0.21 com.mojang/brigadier/1.3.11 com.mojang/logging/1.7.12 com.mojang/authlib/10.0.77 \
    it.unimi.dsi/fastutil/8.5.18 com.google.code.gson/gson/2.15.0 com.google.guava/guava/33.6.0-jre com.google.guava/failureaccess/1.0.3 \
    org.apache.commons/commons-lang3/3.20.0 commons-io/commons-io/2.20.0 org.slf4j/slf4j-api/2.0.17 \
    org.apache.logging.log4j/log4j-api/2.26.0 org.apache.logging.log4j/log4j-core/2.26.0 org.apache.logging.log4j/log4j-slf4j2-impl/2.26.0 org.joml/joml/1.10.9 org.jspecify/jspecify/1.0.1 com.ibm.icu/icu4j/78.3; do
  jar=$(lib "$spec" '*.jar')
  [ -n "$jar" ] && CP=$CP:$jar
done
exec "$JAVA" -Dmc.jar="$JAR" -cp "$CP" "$(dirname "$0")/jar-oracle/${1:-FrameOracle}.java" 2> >(grep -v '^SLF4J' >&2)
