FROM node:26-slim
WORKDIR /app
RUN npm install -g pnpm@10.27.0
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile --prod
COPY server.js ./
ENV PORT=8080
EXPOSE 8080
CMD ["pnpm", "run", "start"]
