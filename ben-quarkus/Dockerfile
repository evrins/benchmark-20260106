FROM maven:3.9-eclipse-temurin-25 AS build
ENV JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true"
WORKDIR /src
COPY pom.xml ./
COPY src ./src
RUN mvn -B -q package -DskipTests -Dquarkus.package.jar.type=uber-jar

FROM eclipse-temurin:25-jre
COPY --from=build /src/target/ben-quarkus-1.0.0-SNAPSHOT-runner.jar /app.jar
ENV QUARKUS_HTTP_PORT=8080
EXPOSE 8080
ENTRYPOINT ["java", "-XX:MaxRAMPercentage=75", "-jar", "/app.jar"]
