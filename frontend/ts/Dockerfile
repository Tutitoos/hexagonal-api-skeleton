FROM node:25-slim AS build
RUN npm install -g pnpm@12.29.0
WORKDIR /app
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
RUN pnpm build

FROM node:25-slim AS run
RUN npm install -g pnpm@12.29.0
WORKDIR /app
ENV NODE_ENV=production APP_ENV=production PORT=3007
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile --prod
COPY --from=build /app/build ./build
USER node
EXPOSE 3007
# SESSION_SECRET (>= 32 bytes) is required, and so is a real data source in lib/services: the process exits at boot without them.
CMD ["pnpm", "start"]
