FROM node:22-slim
WORKDIR /app
RUN corepack enable && corepack prepare pnpm@10.27.0 --activate
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile --prod
COPY server.js ./
ENV PORT=8080
EXPOSE 8080
CMD ["pnpm", "run", "start"]
