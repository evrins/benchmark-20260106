FROM gradle:9.9.4-jdk25 AS build
USER root
ENV JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true"
WORKDIR /src
COPY settings.gradle build.gradle ./
COPY src ./src
RUN gradle --no-daemon bootJar

FROM eclipse-temurin:25-jre
COPY --from=build /src/build/libs/ben-spring-boot-0.0.1-SNAPSHOT.jar /app.jar
ENV SERVER_PORT=8080
EXPOSE 8080
ENTRYPOINT ["java", "-XX:MaxRAMPercentage=75", "-jar", "/app.jar"]
